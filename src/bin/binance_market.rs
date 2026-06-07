use anyhow::{Context, Result};
use binance_sdk::spot::rest_api::KlinesIntervalEnum;
use market_data::BinanceSpotMarketClient;
use std::env;

#[tokio::main]
async fn main() -> Result<()> {
    let symbol = env::args().nth(1).unwrap_or_else(|| "BTCUSDT".to_string());
    let limit = env::args()
        .nth(2)
        .and_then(|raw| raw.parse::<u32>().ok())
        .unwrap_or(10);

    let client = BinanceSpotMarketClient::production(100, 100_000_000)
        .context("create binance spot market client")?;

    let book = client
        .fetch_book_snapshot(&symbol, limit.min(100))
        .await
        .context("fetch book snapshot")?;
    let trades = client
        .fetch_recent_trades(&symbol, limit.min(1000))
        .await
        .context("fetch recent trades")?;
    let klines = client
        .fetch_klines(&symbol, KlinesIntervalEnum::Interval1m, limit.min(1000))
        .await
        .context("fetch klines")?;

    println!("== binance spot market ==");
    println!("symbol={symbol} limit={limit} price_scale=100 quantity_scale=100000000");
    println!(
        "best_bid={:?} best_ask={:?} spread={:?}",
        book.best_bid.as_ref().map(|level| level.price),
        book.best_ask.as_ref().map(|level| level.price),
        book.spread
    );

    if let Some(last_trade) = trades.last() {
        println!(
            "last_trade price={} qty={} ts={}",
            last_trade.price, last_trade.quantity, last_trade.timestamp
        );
    }
    if let Some(last_candle) = klines.last() {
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

    println!("recent_trades={}", trades.len());
    println!("recent_klines={}", klines.len());
    Ok(())
}
