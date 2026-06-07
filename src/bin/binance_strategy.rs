use anyhow::{Context, Result};
use mini_quant_exchange::{
    DEFAULT_BINANCE_LIMIT, normalize_binance_limit, normalize_binance_symbol,
    run_binance_execution_cycle,
};
use std::env;

fn main() -> Result<()> {
    let symbol = normalize_binance_symbol(env::args().nth(1).as_deref());
    let limit = normalize_binance_limit(env::args().nth(2).as_deref(), DEFAULT_BINANCE_LIMIT);

    let cycle = run_binance_execution_cycle(&symbol, limit)
        .map_err(anyhow::Error::msg)
        .context("run binance execution cycle")?;

    println!("== binance execution cycle ==");
    println!(
        "symbol={symbol} bars={} recent_trades={}",
        cycle.market.candles.len(),
        cycle.market.trades.len()
    );
    println!(
        "best_bid={:?} best_ask={:?} spread={:?}",
        cycle.market.book.best_bid.as_ref().map(|level| level.price),
        cycle.market.book.best_ask.as_ref().map(|level| level.price),
        cycle.market.book.spread
    );

    if let Some(last_trade) = cycle.market.trades.last() {
        println!(
            "last_trade price={} qty={} ts={}",
            last_trade.price, last_trade.quantity, last_trade.timestamp
        );
    }
    if let Some(last_candle) = cycle.market.candles.last() {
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

    println!(
        "submitted_orders={} rejected_orders={} executed_trades={} final_position={} final_cash={} fees_paid={} mtm_pnl={}",
        cycle.submitted_orders,
        cycle.rejected_orders,
        cycle.executed_trades,
        cycle.final_position,
        cycle.final_cash,
        cycle.fees_paid,
        cycle.mark_to_market_pnl
    );

    for outcome in cycle.outcomes {
        println!(
            "strategy={} signal={} risk={} execution={} requested_price={} requested_qty={} filled_qty={} open_qty={} post_position={} post_cash={} post_pnl={}",
            outcome.strategy_name,
            outcome.signal_side.unwrap_or_else(|| "HOLD".to_string()),
            outcome.risk_status,
            outcome.execution_status,
            outcome.requested_price.unwrap_or_default(),
            outcome.requested_quantity.unwrap_or_default(),
            outcome.filled_quantity,
            outcome.open_quantity,
            outcome.post_position,
            outcome.post_cash,
            outcome.post_pnl
        );
    }

    for fill in cycle.fills {
        println!(
            "fill strategy={} side={} price={} qty={} fee={} ts={}",
            fill.strategy_name, fill.side, fill.price, fill.quantity, fill.fee, fill.timestamp
        );
    }

    Ok(())
}
