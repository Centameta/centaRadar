use std::io::Write;

use nautilus_model::data::TradeTick;
use nautilus_serialization::arrow::EncodeToRecordBatch;
use parquet::{
    arrow::ArrowWriter,
    errors::{ParquetError, Result},
};

/// Writes one instrument's ordered trade ticks using Nautilus's native Arrow
/// schema. The caller owns the output location and must only publish it after
/// this function succeeds.
pub fn write_trade_parquet<W: Write + Send>(output: W, trades: &[TradeTick]) -> Result<()> {
    let Some(first) = trades.first() else {
        return Err(ParquetError::General("empty trade batch".into()));
    };
    if trades.iter().any(|tick| {
        tick.instrument_id != first.instrument_id
            || tick.price.precision != first.price.precision
            || tick.size.precision != first.size.precision
    }) {
        return Err(ParquetError::General(
            "trade batch must share one instrument and price/size precision".into(),
        ));
    }
    if trades
        .windows(2)
        .any(|pair| pair[0].ts_init > pair[1].ts_init)
    {
        return Err(ParquetError::General(
            "trade batch must be sorted by ts_init".into(),
        ));
    }

    let batch = TradeTick::encode_batch(&first.metadata(), trades)?;
    let mut writer = ArrowWriter::try_new(output, batch.schema(), None)?;
    writer.write(&batch)?;
    writer.close()?;
    Ok(())
}
