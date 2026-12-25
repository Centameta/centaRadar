use std::io::{self, Read};

use trader_ingest::{FeedNormalizer, NewsNormalizer, NewsSource, RawFeedRecord};
use trader_pit_store::{DocumentTimestamps, UtcTimestampNs};

fn main() -> io::Result<()> {
    let mut bytes = Vec::new();
    io::stdin().read_to_end(&mut bytes)?;
    let epoch = UtcTimestampNs::from_unix_nanos(0);
    let normalized = NewsNormalizer(NewsSource::Finnhub).normalize(
        RawFeedRecord {
            bytes: &bytes,
            timestamps: DocumentTimestamps {
                event_period_end: epoch,
                published_or_accepted_at: epoch,
                ingested_at: epoch,
            },
        },
        (),
    )?;
    println!("{}", normalized.data.1);
    Ok(())
}
