use std::io::{Error, ErrorKind};

use jiff::Timestamp;
use serde::Deserialize;
use trader_pit_store::{DocumentTimestamps, UtcTimestampNs};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewsClockFields {
    published_date: String,
    crawl_date: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TiingoNewsClocks {
    pub timestamps: DocumentTimestamps,
    pub crawled_at: UtcTimestampNs,
}

/// Read clock metadata from one Tiingo news item without fetching or storing it.
/// `received_at` is the actual local receipt time, not Tiingo's crawler time.
pub fn tiingo_news_clocks(
    item: &[u8],
    received_at: UtcTimestampNs,
) -> Result<TiingoNewsClocks, Error> {
    if item.len() > 4 * 1024 * 1024 {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Tiingo news item exceeds the 4 MiB limit",
        ));
    }
    let fields = serde_json::from_slice::<NewsClockFields>(item)
        .map_err(|_| Error::new(ErrorKind::InvalidData, "invalid Tiingo news clock fields"))?;
    let published_at = parse_clock(&fields.published_date, "publishedDate")?;
    let crawled_at = parse_clock(&fields.crawl_date, "crawlDate")?;
    if received_at < published_at || received_at < crawled_at {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Tiingo publication or crawl time is later than local receipt",
        ));
    }
    Ok(TiingoNewsClocks {
        timestamps: DocumentTimestamps {
            event_period_end: published_at,
            published_or_accepted_at: published_at,
            ingested_at: received_at,
        },
        crawled_at,
    })
}

fn parse_clock(value: &str, field: &str) -> Result<UtcTimestampNs, Error> {
    let invalid = || Error::new(ErrorKind::InvalidData, format!("invalid Tiingo {field}"));
    let timestamp = value.parse::<Timestamp>().map_err(|_| invalid())?;
    i64::try_from(timestamp.as_nanosecond())
        .map(UtcTimestampNs::from_unix_nanos)
        .map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACKFILL: &[u8] = br#"{
        "id": 13,
        "title": "Synthetic company update",
        "publishedDate": "2023-11-14T22:13:20Z",
        "crawlDate": "2023-11-14T22:14:20.123456789Z"
    }"#;

    #[test]
    fn keeps_backfilled_publication_crawl_and_local_receipt_distinct() {
        let received_at = UtcTimestampNs::from_unix_nanos(1_700_000_061_000_000_001);
        let clocks = tiingo_news_clocks(BACKFILL, received_at).unwrap();
        assert_eq!(
            clocks.timestamps.published_or_accepted_at.unix_nanos(),
            1_700_000_000_000_000_000,
        );
        assert_eq!(clocks.crawled_at.unix_nanos(), 1_700_000_060_123_456_789);
        assert_eq!(clocks.timestamps.ingested_at, received_at);
    }

    #[test]
    fn rejects_missing_crawl_time_and_receipt_before_crawl() {
        let before_crawl = UtcTimestampNs::from_unix_nanos(1_700_000_060_123_456_788);
        assert!(tiingo_news_clocks(BACKFILL, before_crawl).is_err());
        assert!(
            tiingo_news_clocks(
                br#"{"publishedDate":"2023-11-14T22:13:20Z"}"#,
                UtcTimestampNs::from_unix_nanos(1_700_000_061_000_000_001),
            )
            .is_err()
        );
    }
}
