use std::{
    collections::HashSet,
    io::{Error, ErrorKind},
};

use serde::Deserialize;
use serde_json::value::RawValue;
use trader_pit_store::{DocumentTimestamps, UtcTimestampNs};

use crate::{FeedNormalizer, NewsNormalizer, NewsSource, NormalizedFeedRecord, RawFeedRecord};

pub const MAX_FINNHUB_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct CompanyNewsItem {
    id: u64,
    datetime: i64,
    headline: String,
    summary: String,
    source: String,
    url: String,
    related: String,
}

/// Provider metadata and cleaned text remain untrusted. The URL is not fetched.
#[derive(Debug, PartialEq, Eq)]
pub struct FinnhubArticle {
    pub id: u64,
    pub source: String,
    pub url: String,
    pub related: String,
    pub extract: String,
}

/// Decode saved Company News JSON without changing the original bytes of any item.
/// `ingested_at` must be the local archival clock, never a provider timestamp.
pub fn normalize_finnhub_company_news(
    response: &[u8],
    ingested_at: UtcTimestampNs,
) -> Result<Vec<NormalizedFeedRecord<'_, FinnhubArticle>>, Error> {
    if response.len() > MAX_FINNHUB_RESPONSE_BYTES {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Finnhub response exceeds the 4 MiB limit",
        ));
    }

    let items = serde_json::from_slice::<Vec<&RawValue>>(response)
        .map_err(|_| Error::new(ErrorKind::InvalidData, "expected a Finnhub news JSON array"))?;
    let mut ids = HashSet::with_capacity(items.len());
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            let invalid = |reason| {
                Error::new(
                    ErrorKind::InvalidData,
                    format!("Finnhub item {index}: {reason}"),
                )
            };
            let item_bytes = item.get().as_bytes();
            let news: CompanyNewsItem =
                serde_json::from_slice(item_bytes).map_err(|_| invalid("invalid news fields"))?;
            if news.id == 0 || !ids.insert(news.id) {
                return Err(invalid("zero or duplicate article ID"));
            }
            if news.source.trim().is_empty()
                || news.related.trim().is_empty()
                || news.url.trim().is_empty()
            {
                return Err(invalid("missing source, ticker, or URL"));
            }
            let published_ns = news
                .datetime
                .checked_mul(1_000_000_000)
                .filter(|&ns| ns > 0 && ns <= ingested_at.unix_nanos())
                .ok_or_else(|| invalid("invalid publication clock"))?;
            let published = UtcTimestampNs::from_unix_nanos(published_ns);
            let timestamps = DocumentTimestamps {
                event_period_end: published,
                published_or_accepted_at: published,
                ingested_at,
            };
            let normalize = |text: &str| {
                NewsNormalizer(NewsSource::Finnhub)
                    .normalize(
                        RawFeedRecord {
                            bytes: text.as_bytes(),
                            timestamps,
                        },
                        (),
                    )
                    .map(|record| record.data.1)
            };
            let mut extract =
                normalize(&news.headline).map_err(|_| invalid("no visible headline"))?;
            if !news.summary.trim().is_empty() {
                let summary =
                    normalize(&news.summary).map_err(|_| invalid("no visible summary"))?;
                extract.push(' ');
                extract.push_str(&summary);
            }
            Ok(NormalizedFeedRecord {
                raw: RawFeedRecord {
                    bytes: item_bytes,
                    timestamps,
                },
                data: FinnhubArticle {
                    id: news.id,
                    source: news.source,
                    url: news.url,
                    related: news.related,
                    extract,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: &str = r#"{ "id":12, "datetime":1700000000, "source":"Wire", "related":"AAPL",
        "url":"https://example.test/12", "headline":"Sales rose &amp; held",
        "summary":"<p>Up 10%</p><script>hidden</script>" }"#;
    const INGESTED: UtcTimestampNs = UtcTimestampNs::from_unix_nanos(1_700_000_000_000_000_003);

    #[test]
    fn retains_raw_item_and_separates_publication_from_ingestion() {
        let response = format!("[{ITEM}]");
        let result = normalize_finnhub_company_news(response.as_bytes(), INGESTED).unwrap();
        let [item] = result.as_slice() else {
            panic!("expected exactly one article");
        };
        assert_eq!(item.raw.bytes, ITEM.as_bytes());
        assert_eq!(item.data.extract, "Sales rose & held Up 10%");
        assert_eq!(item.raw.timestamps.ingested_at, INGESTED);
        assert_eq!(
            item.raw.timestamps.published_or_accepted_at.unix_nanos(),
            1_700_000_000_000_000_000,
        );
    }

    #[test]
    fn allows_blank_summary_without_losing_headline() {
        let response = format!("[{ITEM}]").replace("<p>Up 10%</p><script>hidden</script>", "");
        let result = normalize_finnhub_company_news(response.as_bytes(), INGESTED).unwrap();
        assert_eq!(result[0].data.extract, "Sales rose & held");
        assert!(
            normalize_finnhub_company_news(b"[]", INGESTED)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn rejects_error_payload_duplicate_ids_and_invalid_clocks() {
        for response in [
            r#"{"error":"unavailable"}"#.into(),
            format!("[{ITEM},{ITEM}]"),
            format!("[{ITEM}]").replace("1700000000", "1700000001"),
            format!("[{ITEM}]").replace("1700000000", "9223372036854775807"),
            format!("[{ITEM}]").replace("\"datetime\":1700000000,", ""),
        ] {
            assert!(normalize_finnhub_company_news(response.as_bytes(), INGESTED).is_err());
        }
    }
}
