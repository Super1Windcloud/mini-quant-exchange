use anyhow::{Context, Result};
use mini_quant_exchange::load_binance_market_overview;
use std::env;

fn main() -> Result<()> {
    let symbol = env::args().nth(1).unwrap_or_else(|| "BTCUSDT".to_string());
    let limit = env::args()
        .nth(2)
        .and_then(|raw| raw.parse::<u32>().ok())
        .unwrap_or(10);

    let overview = load_binance_market_overview(&symbol, limit)
        .map_err(anyhow::Error::msg)
        .context("load binance market overview")?;

    println!("== binance spot market ==");
    println!("symbol={symbol} limit={limit} price_scale=100 quantity_scale=100000000");
    println!(
        "best_bid={:?} best_ask={:?} spread={:?}",
        overview.best_bid, overview.best_ask, overview.spread
    );

    if let Some(last_trade) = overview.trades.last() {
        println!(
            "last_trade price={} qty={} ts={}",
            last_trade.price, last_trade.quantity, last_trade.timestamp
        );
    }
    if let Some(last_candle) = overview.candles.last() {
        println!(
            "last_kline open={} high={} low={} close={} volume={} start_ts={} end_ts={}",
            last_candle.open,
            last_candle.high,
            last_candle.low,
            last_candle.close,
            last_candle.volume,
            last_candle.start_ts,
            last_candle.end_ts
        );
    }

    println!("recent_trades={}", overview.trades.len());
    println!("recent_klines={}", overview.candles.len());
    Ok(())
}
