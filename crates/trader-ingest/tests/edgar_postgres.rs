mod support;

use std::io::Write;

use trader_ingest::edgar_filing_timestamps;
use trader_pit_store::UtcTimestampNs;

#[test]
#[ignore = "requires the migrated disposable PostgreSQL instance from dev-smoke"]
fn edgar_clocks_gate_archived_documents_and_pointers() {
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
    let clocks = edgar_filing_timestamps(
        &payload,
        accession,
        UtcTimestampNs::from_unix_nanos(1_719_929_601_000_000_000),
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
        WHERE event_period_end_ts_ns = 1719705600000000000
          AND published_or_accepted_ts_ns = 1719928800123456789
          AND ingested_ts_ns = 1719929601000000000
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
