use bytes::Bytes;
use jiff::{Timestamp, civil::time};
use nautilus_model::{
    data::TradeTick,
    enums::AggressorSide,
    identifiers::{InstrumentId, TradeId},
    types::{Price, Quantity},
};
use nautilus_serialization::arrow::{DecodeFromRecordBatch, timestamp_data_type};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use trader_ingest::market::{FeedVenue, SaleCondition, Session, SessionTagger, TradingDay};
use trader_pit_store::{UtcTimestampNs, write_trade_parquet};

fn trade(id: &str, price: &str, utc: &str) -> TradeTick {
    let timestamp = utc.parse::<Timestamp>().unwrap().as_nanosecond();
    let nanos = u64::try_from(timestamp).unwrap();
    TradeTick::new(
        InstrumentId::from("FIXTURE.SIM"),
        Price::from(price),
        Quantity::from(100),
        AggressorSide::Buy,
        TradeId::from(id),
        nanos.into(),
        (nanos + 17).into(),
    )
}

#[test]
fn synthetic_regular_trades_round_trip_through_nautilus_parquet() {
    use SaleCondition::{FormT, FormU, RegularEligible};

    let fixture = [
        (
            trade("pre", "999.123456789", "2026-12-21T14:29:59.999999999Z"),
            RegularEligible,
            Session::Pre,
        ),
        (
            trade("open", "100.123456789", "2026-12-21T14:30:00.000000001Z"),
            RegularEligible,
            Session::Regular,
        ),
        (
            trade("form-t", "999.123456789", "2026-12-21T14:30:00.000000002Z"),
            FormT,
            Session::Regular,
        ),
        (
            trade("form-u", "001.123456789", "2026-12-21T14:30:00.000000003Z"),
            FormU,
            Session::Regular,
        ),
        (
            trade("high", "110.123456789", "2026-12-21T14:30:00.000000004Z"),
            RegularEligible,
            Session::Regular,
        ),
        (
            trade("low", "099.123456789", "2026-12-21T14:30:00.000000005Z"),
            RegularEligible,
            Session::Regular,
        ),
        (
            trade("close", "105.123456789", "2026-12-21T20:59:59.999999999Z"),
            RegularEligible,
            Session::Regular,
        ),
        (
            trade("post", "888.123456789", "2026-12-21T21:00:00Z"),
            RegularEligible,
            Session::Post,
        ),
        (
            trade("ats", "777.123456789", "2026-12-22T01:00:00Z"),
            RegularEligible,
            Session::OvernightAts,
        ),
    ];
    let tagger = SessionTagger::new().unwrap();
    let mut accepted = Vec::new();
    for (tick, condition, expected_session) in fixture {
        let at = UtcTimestampNs::from_unix_nanos(tick.ts_event.as_u64().try_into().unwrap());
        let tag = tagger
            .tag(at, FeedVenue::Ats, |_| {
                Some(TradingDay {
                    pre_open: time(4, 0, 0, 0),
                    regular_open: time(9, 30, 0, 0),
                    regular_close: time(16, 0, 0, 0),
                    post_close: time(20, 0, 0, 0),
                })
            })
            .unwrap();
        assert_eq!(tag.session, expected_session, "{}", tick.trade_id);
        if condition.updates_regular_ohlc(tag.session) {
            accepted.push(tick);
        }
    }
    let mut parquet = Vec::new();
    write_trade_parquet(&mut parquet, &accepted).unwrap();

    let reader = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet)).unwrap();
    let schema = reader.schema().clone();
    for clock in ["ts_event", "ts_init"] {
        assert_eq!(
            schema.field_with_name(clock).unwrap().data_type(),
            &timestamp_data_type()
        );
    }
    let metadata = schema.metadata().into();
    let decoded: Vec<_> = reader
        .build()
        .unwrap()
        .flat_map(|batch| TradeTick::decode_batch(&metadata, batch.unwrap()).unwrap())
        .collect();
    assert_eq!(
        decoded
            .iter()
            .map(|tick| tick.trade_id.as_str())
            .collect::<Vec<_>>(),
        ["open", "high", "low", "close"]
    );
    for (original, restored) in accepted.iter().zip(&decoded) {
        assert_eq!(restored.instrument_id, original.instrument_id);
        assert_eq!(restored.price.raw(), original.price.raw());
        assert_eq!(restored.size.raw(), original.size.raw());
        assert_eq!(restored.aggressor_side, original.aggressor_side);
        assert_eq!(restored.ts_event, original.ts_event);
        assert_eq!(restored.ts_init, original.ts_init);
    }
    let prices: Vec<_> = decoded.iter().map(|tick| tick.price).collect();
    let ohlc = [
        prices[0],
        *prices.iter().max().unwrap(),
        *prices.iter().min().unwrap(),
        *prices.last().unwrap(),
    ];
    assert_eq!(
        ohlc,
        [
            "100.123456789",
            "110.123456789",
            "099.123456789",
            "105.123456789"
        ]
        .map(Price::from)
    );
}

#[test]
fn rejects_mixed_instruments_and_reversed_init_timestamps_without_writing() {
    let early = trade("early", "100.123456789", "2026-12-21T14:30:00.000000001Z");
    let late = trade("late", "100.123456789", "2026-12-21T14:30:00.000000002Z");
    let other = TradeTick {
        instrument_id: InstrumentId::from("OTHER.SIM"),
        ..late
    };
    for ticks in [[early, other], [late, early]] {
        let mut parquet = Vec::new();
        assert!(write_trade_parquet(&mut parquet, &ticks).is_err());
        assert!(parquet.is_empty());
    }
}
