//! Plane B point-in-time storage boundary.

mod trade_parquet;

pub use trade_parquet::write_trade_parquet;

/// A UTC Unix timestamp in nanoseconds, matching PostgreSQL `bigint` and Arrow `Timestamp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UtcTimestampNs(i64);

impl UtcTimestampNs {
    pub const fn from_unix_nanos(nanos: i64) -> Self {
        Self(nanos)
    }

    pub const fn unix_nanos(self) -> i64 {
        self.0
    }
}

/// The reporting period, source availability, and local availability are independent clocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentTimestamps {
    pub event_period_end: UtcTimestampNs,
    pub published_or_accepted_at: UtcTimestampNs,
    pub ingested_at: UtcTimestampNs,
}

impl DocumentTimestamps {
    /// Visibility starts once both the source and local store have the document.
    /// The reporting period is descriptive, not an availability timestamp.
    pub fn is_visible_at(self, as_of: UtcTimestampNs) -> bool {
        self.published_or_accepted_at <= as_of && self.ingested_at <= as_of
    }
}

#[cfg(test)]
mod tests {
    use super::{DocumentTimestamps, UtcTimestampNs};

    #[test]
    fn document_visibility_requires_both_clocks_at_or_before_cutoff() {
        let cutoff = 1_720_137_600_000_000_000;
        let ns = UtcTimestampNs::from_unix_nanos;
        for (case, event, publication, ingestion, expected) in [
            ("both earlier", cutoff - 2, cutoff - 1, cutoff - 1, true),
            ("both equal", cutoff - 2, cutoff, cutoff, true),
            ("late publication", cutoff - 2, cutoff + 1, cutoff, false),
            ("late ingestion", cutoff - 2, cutoff, cutoff + 1, false),
            ("both late", cutoff - 2, cutoff + 1, cutoff + 2, false),
            ("future reporting period", cutoff + 1, cutoff, cutoff, true),
        ] {
            let timestamps = DocumentTimestamps {
                event_period_end: ns(event),
                published_or_accepted_at: ns(publication),
                ingested_at: ns(ingestion),
            };
            assert_eq!(timestamps.is_visible_at(ns(cutoff)), expected, "{case}");
        }
    }
}
