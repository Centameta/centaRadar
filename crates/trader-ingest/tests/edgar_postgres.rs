use std::{
    io::Write,
    process::{Command, Stdio},
};

use trader_ingest::edgar_filing_timestamps;
use trader_pit_store::UtcTimestampNs;

#[test]
#[ignore = "requires the migrated disposable PostgreSQL instance from dev-smoke"]
fn edgar_clocks_gate_archived_documents_and_pointers() {
    let payload = r#"{"filings":{"recent":{
        "accessionNumber":["0000000000-24-000001"],
        "reportDate":["2024-06-30"],
        "acceptanceDateTime":["2024-07-02T10:00:00.123456789-04:00"]
    }}}"#;
    let accession = "0000000000-24-000001";
    let clocks = edgar_filing_timestamps(
        payload.as_bytes(),
        accession,
        UtcTimestampNs::from_unix_nanos(1_719_929_601_000_000_000),
    )
    .expect("decode SEC submissions fixture");
    let mut psql = Command::new("psql")
        .args(["-XAtq", "-w", "-v", "ON_ERROR_STOP=1", "-f", "-"])
        .args(["-v", &format!("accession={accession}")])
        .args(["-v", &format!("payload={payload}")])
        .args([
            "-v",
            &format!("period={}", clocks.event_period_end.unix_nanos()),
        ])
        .args([
            "-v",
            &format!("accepted={}", clocks.published_or_accepted_at.unix_nanos()),
        ])
        .args([
            "-v",
            &format!("ingested={}", clocks.ingested_at.unix_nanos()),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start psql");
    psql.stdin
        .take()
        .expect("open psql input")
        .write_all(
            br"
BEGIN;
SELECT public.pit_archive_document(
    :'accession', 'filing', :'period', :'accepted', :'ingested', convert_to(:'payload', 'UTF8')
)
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
          AND raw_bytes = convert_to(:'payload', 'UTF8')
    ),
    EXISTS (
        SELECT FROM public.pit_pointer_at(:'pointer_id', :'ingested')
        WHERE document_id = :'accession' AND cleaned_extract = 'fixture extract'
    );
ROLLBACK;
",
        )
        .expect("send fixture SQL to psql");
    let output = psql.wait_with_output().expect("wait for psql");
    assert!(
        output.status.success(),
        "psql exited with {}",
        output.status
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "t|t|t|t",
        "EDGAR document or pointer failed the PIT clock and raw-byte checks",
    );
}
