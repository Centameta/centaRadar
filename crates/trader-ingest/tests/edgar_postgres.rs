mod support;

use std::{
    env,
    io::{self, Read, Write},
};

use trader_ingest::edgar_filing_timestamps;
use trader_pit_store::UtcTimestampNs;

#[test]
#[ignore = "requires the migrated disposable PostgreSQL instance from dev-smoke"]
fn edgar_clocks_gate_archived_documents_and_pointers() {
    let (payload, accession, expected_period, expected_accepted, ingested) =
        match env::var("EDGAR_SNAPSHOT_STDIN").as_deref() {
            Ok("1") => {
                let mut payload = Vec::new();
                io::stdin()
                    .take(4 * 1024 * 1024 + 1)
                    .read_to_end(&mut payload)
                    .expect("read SEC snapshot");
                assert!(
                    payload.len() <= 4 * 1024 * 1024,
                    "SEC snapshot exceeds 4 MiB"
                );
                (
                    payload,
                    "0001790565-22-000015",
                    1_669_593_600_000_000_000i64,
                    1_669_826_556_000_000_000i64,
                    support::unix_now_ns(),
                )
            }
            Ok("0") | Err(env::VarError::NotPresent) => {
                let accession = "0000000000-24-000001";
                let payload = serde_json::to_vec(&serde_json::json!({
                    "filings": {"recent": {
                        "accessionNumber": [accession],
                        "reportDate": ["2024-06-30"],
                        "acceptanceDateTime": ["2024-07-02T10:00:00.123456789-04:00"]
                    }},
                    "descriptions": "x".repeat(256 * 1024),
                }))
                .expect("encode SEC submissions fixture");
                (
                    payload,
                    accession,
                    1_719_705_600_000_000_000,
                    1_719_928_800_123_456_789,
                    1_719_929_601_000_000_000,
                )
            }
            _ => panic!("EDGAR_SNAPSHOT_STDIN must be 0 or 1"),
        };
    let clocks = edgar_filing_timestamps(
        &payload,
        accession,
        UtcTimestampNs::from_unix_nanos(ingested),
    )
    .expect("decode SEC submissions fixture");
    let output = support::psql(
        &[
            "-v",
            &format!("accession={accession}"),
            "-v",
            &format!("period={}", clocks.event_period_end.unix_nanos()),
            "-v",
            &format!("accepted={}", clocks.published_or_accepted_at.unix_nanos()),
            "-v",
            &format!("ingested={}", clocks.ingested_at.unix_nanos()),
            "-v",
            &format!("expected_period={expected_period}"),
            "-v",
            &format!("expected_accepted={expected_accepted}"),
            "-v",
            &format!("expected_ingested={ingested}"),
        ],
        |input| {
            input
                .write_all(
                    b"
BEGIN;
CREATE TEMP TABLE fixture_payload (hex text NOT NULL);
COPY fixture_payload FROM STDIN;
",
                )
                .expect("begin payload transfer");
            writeln!(input, "{}", support::hex_copy_field(&payload))
                .expect("transfer SEC payload bytes");
            input
                .write_all(
                    br"\.
SELECT public.pit_archive_document(
    :'accession', 'filing', :'period', :'accepted', :'ingested', decode(hex, 'hex')
)
FROM fixture_payload
\gset archive_
SELECT public.pit_archive_pointer(:'accession', 'fixture extract') AS pointer_id
\gset
SELECT
    NOT EXISTS (SELECT FROM public.pit_document_at(:'accession', :'accepted')),
    NOT EXISTS (SELECT FROM public.pit_pointer_at(:'pointer_id', :'ingested'::bigint - 1)),
    EXISTS (
        SELECT FROM public.pit_document_at(:'accession', :'ingested')
        WHERE event_period_end_ts_ns = :'expected_period'
          AND published_or_accepted_ts_ns = :'expected_accepted'
          AND ingested_ts_ns = :'expected_ingested'
          AND raw_bytes = (SELECT decode(hex, 'hex') FROM fixture_payload)
    ),
    EXISTS (
        SELECT FROM public.pit_pointer_at(:'pointer_id', :'ingested')
        WHERE document_id = :'accession' AND cleaned_extract = 'fixture extract'
    );
ROLLBACK;
",
                )
                .expect("send fixture SQL to psql");
        },
    );
    assert_eq!(
        output.trim(),
        "t|t|t|t",
        "EDGAR document or pointer failed the PIT clock and raw-byte checks",
    );
}
