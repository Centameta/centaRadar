//! Plane B feed normalization boundary.

mod edgar;
mod finnhub;
pub mod market;
mod news;
mod pacing;
mod tiingo;
mod xbrl;

pub use edgar::edgar_filing_timestamps;
pub use finnhub::{FinnhubArticle, MAX_FINNHUB_RESPONSE_BYTES, normalize_finnhub_company_news};
pub use news::{NewsNormalizer, NewsSource};
pub use pacing::{EdgarUserAgent, FeedPacer, FeedQuota};
pub use tiingo::{TiingoNewsClocks, tiingo_news_clocks};
pub use xbrl::{FilingContext, XbrlConcept, XbrlFact, XbrlNormalizer};

use trader_pit_store::DocumentTimestamps;

pub struct RawFeedRecord<'a> {
    pub bytes: &'a [u8],
    pub timestamps: DocumentTimestamps,
}

pub struct NormalizedFeedRecord<'a, T> {
    pub raw: RawFeedRecord<'a>,
    pub data: T,
}

pub trait FeedNormalizer<Input> {
    type Output;
    type Error;

    fn normalize<'a>(
        &self,
        raw: RawFeedRecord<'a>,
        input: Input,
    ) -> Result<NormalizedFeedRecord<'a, Self::Output>, Self::Error>;
}
