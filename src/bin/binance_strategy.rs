use anyhow::{Context, Result};
use binance_sdk::spot::rest_api::KlinesIntervalEnum;
use market_data::BinanceSpotMarketClient;
use std::env;
use strategy_engine::{
    MeanReversionStrategy, MovingAverageCrossStrategy, Strategy, StrategyConfig,
};

#[tokio::main]
async fn main() -> Result<()> {
    let symbol = env::args().nth(1).unwrap_or_else(|| "BTCUSDT".to_string());
    let limit = env::args()
        .nth(2)
        .and_then(|raw| raw.parse::<u32>().ok())
        .unwrap_or(30);

    let client = BinanceSpotMarketClient::production(100, 100_000_000)
        .context("create binance spot market client")?;

    let book = client
        .fetch_book_snapshot(&symbol, 20)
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

    let config = StrategyConfig {
        short_window: 5,
        long_window: 20,
        order_quantity: 100_000,
        price_offset_ticks: 5,
        reversion_threshold_bps: 50,
    };

    let strategies: Vec<Box<dyn Strategy>> = vec![
        Box::new(MovingAverageCrossStrategy::new(config)),
        Box::new(MeanReversionStrategy::new(config)),
    ];

    println!("== binance strategy observer ==");
    println!(
        "symbol={symbol} bars={} recent_trades={}",
        klines.len(),
        trades.len()
    );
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
            "last_candle open={} high={} low={} close={} volume={} start_ts={} end_ts={}",
            last_candle.open,
            last_candle.high,
            last_candle.low,
            last_candle.close,
            last_candle.volume,
            last_candle.start_ts,
            last_candle.end_ts
        );
    }

    for strategy in strategies {
        let order = strategy.generate_order(format!("{}-live", strategy.name()), &klines);
        match order {
            Some(order) => {
                println!(
                    "strategy={} signal_side={:?} order_price={} order_qty={} order_ts={}",
                    strategy.name(),
                    order.side,
                    order.price,
                    order.quantity,
                    order.timestamp
                );
            }
            None => {
                println!("strategy={} signal=HOLD", strategy.name());
            }
        }
    }

    Ok(())
}
