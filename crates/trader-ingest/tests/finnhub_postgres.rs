mod support;

use std::{
    env,
    io::{self, Read, Write},
    time::{SystemTime, UNIX_EPOCH},
};

use trader_ingest::{MAX_FINNHUB_RESPONSE_BYTES, normalize_finnhub_company_news};
use trader_pit_store::UtcTimestampNs;

#[test]
#[ignore = "requires the migrated disposable PostgreSQL instance from dev-smoke"]
fn finnhub_clocks_gate_archived_documents_and_pointers() {
    let (response, ingested) = match env::var("FINNHUB_FIXTURE_STDIN").as_deref() {
        Ok("1") => {
            let mut response = Vec::new();
            io::stdin()
                .take(MAX_FINNHUB_RESPONSE_BYTES as u64 + 1)
                .read_to_end(&mut response)
                .expect("read saved Finnhub response");
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before Unix epoch")
                .as_nanos();
            (response, i64::try_from(nanos).expect("clock out of range"))
        }
        Ok("0") | Err(env::VarError::NotPresent) => (
            br#"[{"id":7,"datetime":1700000000,"headline":"Test headline","summary":"Test summary","source":"Fixture","url":"https://example.test/7","related":"AAPL"}]"#
                .to_vec(),
            1_700_000_001_000_000_000,
        ),
        _ => panic!("FINNHUB_FIXTURE_STDIN must be 0 or 1"),
    };
    let records =
        normalize_finnhub_company_news(&response, UtcTimestampNs::from_unix_nanos(ingested))
            .expect("normalize Finnhub response");
    assert!(!records.is_empty(), "expected at least one Finnhub item");

    let output = support::psql(&[], |input| {
        input
            .write_all(
                b"
BEGIN;
CREATE TEMP TABLE fixture_news (
    document_id text PRIMARY KEY, published bigint NOT NULL, ingested bigint NOT NULL,
    raw_hex text, clean_hex text
);
COPY fixture_news FROM STDIN;
",
            )
            .expect("begin news transfer");
        for record in &records {
            writeln!(
                input,
                "finnhub:{}\t{}\t{}\t{}\t{}",
                record.data.id,
                record.raw.timestamps.published_or_accepted_at.unix_nanos(),
                record.raw.timestamps.ingested_at.unix_nanos(),
                support::hex_copy_field(record.raw.bytes),
                support::hex_copy_field(record.data.extract.as_bytes()),
            )
            .expect("transfer Finnhub item");
        }
        input
            .write_all(
                br"\.
CREATE TEMP TABLE fixture_archived AS
SELECT document_id, published, ingested, decode(raw_hex, 'hex') AS original,
       convert_from(decode(clean_hex, 'hex'), 'UTF8') AS cleaned
FROM fixture_news;
DO $$
BEGIN
    PERFORM public.pit_archive_document(
        document_id, 'news', published, published, ingested, original
    ) FROM fixture_archived;
END;
$$;
CREATE TEMP TABLE fixture_pointers AS
SELECT document_id, public.pit_archive_pointer(document_id, cleaned) AS pointer_id
FROM fixture_archived;
SELECT count(*),
       count(*) FILTER (WHERE
           NOT EXISTS (SELECT FROM public.pit_document_at(a.document_id, a.ingested - 1))
           AND NOT EXISTS (SELECT FROM public.pit_pointer_at(p.pointer_id, a.ingested - 1))
           AND EXISTS (
               SELECT FROM public.pit_document_at(a.document_id, a.ingested) d
               WHERE d.event_period_end_ts_ns = a.published
                 AND d.published_or_accepted_ts_ns = a.published
                 AND d.ingested_ts_ns = a.ingested
                 AND d.raw_bytes = a.original
           )
           AND EXISTS (
               SELECT FROM public.pit_pointer_at(p.pointer_id, a.ingested) s
               WHERE s.document_id = a.document_id AND s.cleaned_extract = a.cleaned
           )
       )
FROM fixture_archived a JOIN fixture_pointers p USING (document_id);
ROLLBACK;
",
            )
            .expect("send Finnhub PIT assertions");
    });
    let count = records.len();
    assert_eq!(
        output.trim(),
        format!("{count}|{count}"),
        "some Finnhub items failed the PIT cutoff, byte, or extract checks"
    );
    eprintln!("Verified PostgreSQL cutoff and raw/clean content for {count} Finnhub items");
}
