use std::{
    env,
    io::{self, Error, ErrorKind, Read},
};

use trader_ingest::{MAX_FINNHUB_RESPONSE_BYTES, normalize_finnhub_company_news};
use trader_pit_store::UtcTimestampNs;

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [ingested] = args.as_slice() else {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "expected one local ingestion clock in Unix nanoseconds",
        ));
    };
    let ingested = ingested
        .parse::<i64>()
        .map_err(|_| Error::new(ErrorKind::InvalidInput, "invalid ingestion clock"))?;
    let mut response = Vec::new();
    io::stdin()
        .take(MAX_FINNHUB_RESPONSE_BYTES as u64 + 1)
        .read_to_end(&mut response)?;
    let records =
        normalize_finnhub_company_news(&response, UtcTimestampNs::from_unix_nanos(ingested))?;
    println!("Normalized {} Finnhub articles", records.len());
    Ok(())
}
