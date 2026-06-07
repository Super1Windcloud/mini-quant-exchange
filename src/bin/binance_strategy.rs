use anyhow::{Context, Result};
use mini_quant_exchange::{
    DEFAULT_BINANCE_LIMIT, evaluate_binance_strategy_signals, load_binance_market_overview,
    normalize_binance_limit, normalize_binance_symbol,
};
use std::env;

fn main() -> Result<()> {
    let symbol = normalize_binance_symbol(env::args().nth(1).as_deref());
    let limit = normalize_binance_limit(env::args().nth(2).as_deref(), DEFAULT_BINANCE_LIMIT);

    let overview = load_binance_market_overview(&symbol, limit)
        .map_err(anyhow::Error::msg)
        .context("load binance market overview")?;
    let signals = evaluate_binance_strategy_signals(&overview.candles);

    println!("== binance strategy observer ==");
    println!(
        "symbol={symbol} bars={} recent_trades={}",
        overview.candles.len(),
        overview.trades.len()
    );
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

    for signal in signals {
        match signal.signal_side {
            Some(side) => {
                println!(
                    "strategy={} signal_side={} order_price={} order_qty={} order_ts={}",
                    signal.strategy_name,
                    side,
                    signal.order_price.unwrap_or_default(),
                    signal.order_quantity.unwrap_or_default(),
                    signal.order_timestamp.unwrap_or_default()
                );
            }
            None => {
                println!("strategy={} signal=HOLD", signal.strategy_name);
            }
        }
    }

    Ok(())
}
