use std::{
    env,
    error::Error,
    fs::OpenOptions,
    io::{self, BufRead},
    path::Path,
};

use jiff::{
    civil::{Date, Time, time},
    tz::TimeZone,
};
use nautilus_model::{
    data::TradeTick,
    enums::AggressorSide,
    identifiers::{InstrumentId, TradeId},
    types::{Price, Quantity},
};
use trader_ingest::market::{FeedVenue, SaleCondition, Session, SessionTagger, TradingDay};
use trader_pit_store::{UtcTimestampNs, write_trade_parquet};

const HEADER: &str = "Time|Exchange|Symbol|Sale Condition|Trade Volume|Trade Price|Trade Stop Stock Indicator|Trade Correction Indicator|Sequence Number|Trade Id|Source of Trade|Trade Reporting Facility|Participant Timestamp|Trade Reporting Facility TRF Timestamp|Trade Through Exempt Indicator";
const STANDARD_DAY: TradingDay = TradingDay {
    pre_open: time(4, 0, 0, 0),
    regular_open: time(9, 30, 0, 0),
    regular_close: time(16, 0, 0, 0),
    post_close: time(20, 0, 0, 0),
};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [date, instrument, path] = args.as_slice() else {
        return Err("usage: nyse_taq YYYY-MM-DD SYMBOL.VENUE OUTPUT.parquet < sample.txt".into());
    };
    let date = date.parse::<Date>()?;
    let instrument = instrument.parse::<InstrumentId>()?;
    let mut lines = io::stdin().lock().lines();
    if lines.next().transpose()?.as_deref() != Some(HEADER) {
        return Err("unexpected NYSE Daily TAQ trade header".into());
    }

    let eastern = TimeZone::get("America/New_York")?;
    let tagger = SessionTagger::new()?;
    let session = |ts| {
        tagger
            .tag(UtcTimestampNs::from_unix_nanos(ts), FeedVenue::Nms, |d| {
                (d == date).then_some(STANDARD_DAY)
            })
            .map(|tag| tag.session)
    };
    let mut stats = [0; 3];
    let mut trades = Vec::new();
    for (index, line) in lines.enumerate() {
        let line = line?;
        let fields: Vec<_> = line.split('|').collect();
        let row: [&str; 15] = fields
            .try_into()
            .map_err(|_| format!("line {}: expected 15 trade fields", index + 2))?;
        if row[2] != instrument.symbol.as_str() {
            continue;
        }
        let condition = sale_condition(row[10], row[3])?;
        stats[0] += usize::from(condition == SaleCondition::FormT);
        stats[1] += usize::from(condition == SaleCondition::FormU);
        stats[2] += usize::from(row[7] != "00");
        // Only uncorrected, plain trades are eligible in this fixture importer.
        if row[7] != "00" || condition != SaleCondition::RegularEligible {
            continue;
        }
        let published = utc_ns(date, row[0], &eastern)?;
        if !condition.updates_regular_ohlc(session(published)?) {
            continue;
        }
        let event = utc_ns(date, row[12], &eastern)?;
        if session(event)? != Session::Regular {
            continue;
        }
        let price = row[5].parse::<Price>()?;
        let size = row[4].parse::<Quantity>()?;
        if price.precision > 9 || size.precision > 9 {
            return Err(format!("line {}: unsupported price or size precision", index + 2).into());
        }
        trades.push(TradeTick::new_checked(
            instrument,
            Price::from_raw_checked(price.raw(), 9)?,
            Quantity::from_raw_checked(size.raw(), 9)?,
            AggressorSide::NoAggressor,
            TradeId::new_checked(row[8])?,
            u64::try_from(event)?.into(),
            u64::try_from(published)?.into(),
        )?);
    }
    if trades.is_empty() {
        return Err("no eligible trades for requested instrument and session".into());
    }
    let output = Path::new(path);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    if let Err(error) = write_trade_parquet(file, &trades) {
        std::fs::remove_file(output)?;
        return Err(error.into());
    }
    println!(
        "{} trades written; excluded flags: {} T, {} U, {} nonzero correction codes",
        trades.len(),
        stats[0],
        stats[1],
        stats[2]
    );
    Ok(())
}

fn sale_condition(tape: &str, value: &str) -> Result<SaleCondition, &'static str> {
    use SaleCondition::{FormT, FormU, OtherIneligible, RegularEligible};
    if !matches!(tape, "C" | "N") {
        return Err("unrecognized TAQ source of trade");
    }
    Ok(if value.contains('U') {
        FormU
    } else if value.contains('T') {
        FormT
    } else if (tape == "C" && value.trim().is_empty()) || (tape == "N" && value.trim() == "@") {
        RegularEligible
    } else {
        OtherIneligible
    })
}

fn utc_ns(date: Date, field: &str, eastern: &TimeZone) -> Result<i64, Box<dyn Error>> {
    if field.len() != 15 || !field.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("expected a 15-digit TAQ timestamp (HHMMSS plus nanoseconds)".into());
    }
    let time = Time::new(
        field[0..2].parse()?,
        field[2..4].parse()?,
        field[4..6].parse()?,
        field[6..15].parse()?,
    )?;
    let timestamp = eastern
        .to_ambiguous_timestamp(date.to_datetime(time))
        .unambiguous()?;
    Ok(i64::try_from(timestamp.as_nanosecond())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_tape_specific_plain_codes_and_filters_combined_flags() {
        assert_eq!(
            sale_condition("C", "    "),
            Ok(SaleCondition::RegularEligible)
        );
        assert_eq!(
            sale_condition("N", "@   "),
            Ok(SaleCondition::RegularEligible)
        );
        assert_eq!(sale_condition("N", "@ T "), Ok(SaleCondition::FormT));
        assert_eq!(sale_condition("C", "U   "), Ok(SaleCondition::FormU));
        assert_eq!(
            sale_condition("C", "I   "),
            Ok(SaleCondition::OtherIneligible)
        );
        assert!(sale_condition("unknown", " ").is_err());
    }

    #[test]
    fn converts_eastern_civil_clocks_at_nanosecond_precision() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let date = "2026-07-01".parse().unwrap();
        let expected = "2026-07-01T13:30:00.123456789Z"
            .parse::<jiff::Timestamp>()
            .unwrap();
        assert_eq!(
            i128::from(utc_ns(date, "093000123456789", &zone).unwrap()),
            expected.as_nanosecond()
        );
        assert!(utc_ns(date, "09300012345678%", &zone).is_err());
        assert!(utc_ns("2026-11-01".parse().unwrap(), "013000000000000", &zone).is_err());
    }
}
