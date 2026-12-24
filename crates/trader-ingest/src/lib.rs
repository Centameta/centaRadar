//! Plane B feed normalization boundary.

pub mod market;
mod news;
mod pacing;
mod xbrl;

pub use news::{NewsNormalizer, NewsSource};
pub use pacing::{EdgarUserAgent, FeedPacer, FeedQuota};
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
