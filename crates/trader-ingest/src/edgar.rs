use std::io::{Error, ErrorKind};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::Deserialize;
use trader_pit_store::{DocumentTimestamps, UtcTimestampNs};

#[derive(Deserialize)]
struct Submissions {
    filings: Filings,
}

#[derive(Deserialize)]
struct Filings {
    recent: RecentFilings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecentFilings {
    accession_number: Vec<String>,
    report_date: Vec<String>,
    acceptance_date_time: Vec<String>,
}

/// Derive PIT clocks for one accession in a downloaded SEC submissions response.
/// `ingested_at` must be the local archival time, not the SEC acceptance time.
pub fn edgar_filing_timestamps(
    submissions: &[u8],
    accession: &str,
    ingested_at: UtcTimestampNs,
) -> Result<DocumentTimestamps, Error> {
    let filings = serde_json::from_slice::<Submissions>(submissions)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?
        .filings
        .recent;
    let len = filings.accession_number.len();
    if filings.report_date.len() != len || filings.acceptance_date_time.len() != len {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "misaligned SEC filing columns",
        ));
    }

    let mut matches = filings
        .accession_number
        .iter()
        .enumerate()
        .filter(|(_, number)| *number == accession);
    let Some((index, _)) = matches.next() else {
        return Err(Error::new(ErrorKind::NotFound, "SEC accession not found"));
    };
    if matches.next().is_some() {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "duplicate SEC accession",
        ));
    }

    let report_date = filings.report_date[index]
        .parse::<Date>()
        .and_then(|date| date.at(0, 0, 0, 0).to_zoned(TimeZone::UTC))
        .map_err(|error| invalid_clock("reportDate", error))?;
    let accepted = filings.acceptance_date_time[index]
        .parse::<Timestamp>()
        .map_err(|error| invalid_clock("acceptanceDateTime", error))?;
    Ok(DocumentTimestamps {
        event_period_end: to_ns("reportDate", report_date.timestamp())?,
        published_or_accepted_at: to_ns("acceptanceDateTime", accepted)?,
        ingested_at,
    })
}

fn to_ns(field: &str, timestamp: Timestamp) -> Result<UtcTimestampNs, Error> {
    i64::try_from(timestamp.as_nanosecond())
        .map(UtcTimestampNs::from_unix_nanos)
        .map_err(|error| invalid_clock(field, error))
}

fn invalid_clock(field: &str, error: impl std::fmt::Display) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!("invalid SEC {field}: {error}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn submissions(accessions: &[&str], dates: &[&str], accepted: &[&str]) -> Vec<u8> {
        serde_json::to_vec(&json!({"filings": {"recent": {
            "accessionNumber": accessions,
            "reportDate": dates,
            "acceptanceDateTime": accepted
        }}}))
        .unwrap()
    }

    #[test]
    fn selects_matching_accession_and_keeps_all_three_clocks() {
        let body = submissions(
            &["base", "amendment"],
            &["2024-06-30", "2024-06-30"],
            &[
                "2024-07-01T10:00:00Z",
                "2024-07-02T10:00:00.123456789-04:00",
            ],
        );
        let ns = UtcTimestampNs::from_unix_nanos;
        let ingested = ns(1_719_929_601_000_000_000);
        let clocks = edgar_filing_timestamps(&body, "amendment", ingested).unwrap();
        assert_eq!(clocks.event_period_end, ns(1_719_705_600_000_000_000));
        assert_eq!(
            clocks.published_or_accepted_at,
            ns(1_719_928_800_123_456_789)
        );
        assert!(!clocks.is_visible_at(clocks.published_or_accepted_at));
        assert_eq!(clocks.ingested_at, ingested);
        assert!(clocks.is_visible_at(ingested));
    }

    #[test]
    fn rejects_unknown_ambiguous_or_malformed_source_clocks() {
        let accepted = "2024-07-01T10:00:00Z";
        for (accessions, dates, times, kind) in [
            (
                vec!["other"],
                vec!["2024-06-30"],
                vec![accepted],
                ErrorKind::NotFound,
            ),
            (
                vec!["match", "match"],
                vec!["2024-06-30"; 2],
                vec![accepted; 2],
                ErrorKind::InvalidData,
            ),
            (
                vec!["match"],
                vec![],
                vec![accepted],
                ErrorKind::InvalidData,
            ),
            (
                vec!["match"],
                vec![""],
                vec![accepted],
                ErrorKind::InvalidData,
            ),
            (
                vec!["match"],
                vec!["2024-06-30"],
                vec!["2024-07-01T10:00:00"],
                ErrorKind::InvalidData,
            ),
            (
                vec!["match"],
                vec!["2024-06-30"],
                vec!["2400-07-01T10:00:00Z"],
                ErrorKind::InvalidData,
            ),
        ] {
            let body = submissions(&accessions, &dates, &times);
            assert_eq!(
                edgar_filing_timestamps(&body, "match", UtcTimestampNs::from_unix_nanos(0))
                    .unwrap_err()
                    .kind(),
                kind,
            );
        }
    }
}
