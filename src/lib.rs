use backtest_engine::{BacktestConfig, BacktestEngine, BacktestResult};
use binance_sdk::spot::rest_api::KlinesIntervalEnum;
use kline_generator::KlineGenerator;
use market_data::{BinanceSpotMarketClient, MarketDataEngine};
use matching_engine::MatchingEngine;
use orderbook::{OrderRequest, Side, Trade};
use risk_engine::{RiskEngine, RiskLimits};
use strategy_engine::{
    MeanReversionStrategy, MovingAverageCrossStrategy, Strategy, StrategyConfig,
};
use tokio::runtime::Builder;
use web_ui::{
    BinanceCandleRow, BinanceMarketData, BinanceTradeRow, DashboardData, render_dashboard,
};

pub fn build_demo_dashboard_html() -> String {
    let (snapshots, backtests) = build_demo_dashboard_parts();

    render_dashboard(&DashboardData {
        title: "Mini Quant Exchange Demo",
        snapshots,
        backtests,
        binance_market: None,
    })
}

pub fn build_demo_dashboard_with_binance_html(symbol: &str, limit: u32) -> Result<String, String> {
    let (snapshots, backtests) = build_demo_dashboard_parts();
    let binance_market = fetch_binance_market_data(symbol, limit)?;

    Ok(render_dashboard(&DashboardData {
        title: "Mini Quant Exchange Demo",
        snapshots,
        backtests,
        binance_market: Some(binance_market),
    }))
}

fn build_demo_dashboard_parts() -> (Vec<market_data::MarketSnapshot>, Vec<BacktestResult>) {
    let risk_engine = RiskEngine::new(RiskLimits {
        max_order_qty: 20,
        max_notional: 60_000,
        price_band_bps: 1_000,
    });
    let mut matching_engine = MatchingEngine::new();
    let mut kline_generator = KlineGenerator::new(60);
    let mut market_data = MarketDataEngine::default();

    seed_liquidity(&mut matching_engine);

    let demo_orders = vec![
        OrderRequest::new("ext-buy-1", Side::Buy, 10002, 3, 0),
        OrderRequest::new("ext-sell-1", Side::Sell, 9998, 2, 20),
        OrderRequest::new("ext-buy-2", Side::Buy, 10005, 4, 65),
        OrderRequest::new("ext-sell-2", Side::Sell, 10001, 5, 90),
        OrderRequest::new("ext-buy-3", Side::Buy, 10008, 3, 130),
    ];

    for order in demo_orders {
        if risk_engine
            .evaluate(&order, matching_engine.mid_price())
            .is_ok()
        {
            let report = matching_engine.submit(order);
            for trade in &report.trades {
                let _ = kline_generator.on_trade(trade);
            }
            let _ = market_data.publish(
                report.snapshot.clone(),
                report.trades.last().cloned(),
                kline_generator.latest().cloned(),
            );
        }
    }

    let _ = matching_engine.cancel("ext-sell-2");
    let _ = kline_generator.finalize();

    let strategy_config = StrategyConfig {
        short_window: 2,
        long_window: 3,
        order_quantity: 2,
        price_offset_ticks: 2,
        reversion_threshold_bps: 40,
    };
    let backtest_config = BacktestConfig {
        initial_cash: 100_000,
        fee_bps: 8,
        slippage_ticks: 1,
        max_abs_position: 6,
        cancel_stale_quotes: true,
    };
    let tape = historical_tape();
    let backtests = vec![
        run_backtest(
            Box::new(MovingAverageCrossStrategy::new(strategy_config)),
            risk_engine,
            backtest_config,
            &tape,
        ),
        run_backtest(
            Box::new(MeanReversionStrategy::new(strategy_config)),
            risk_engine,
            backtest_config,
            &tape,
        ),
    ];

    (market_data.snapshots().to_vec(), backtests)
}

pub fn build_binance_strategy_dashboard_html(symbol: &str, limit: u32) -> Result<String, String> {
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;

    runtime.block_on(async move {
        let client = BinanceSpotMarketClient::production(100, 100_000_000)
            .map_err(|error| error.to_string())?;
        let book = client
            .fetch_book_snapshot(symbol, 20)
            .await
            .map_err(|error| error.to_string())?;
        let trades = client
            .fetch_recent_trades(symbol, limit.min(1000))
            .await
            .map_err(|error| error.to_string())?;
        let klines = client
            .fetch_klines(symbol, KlinesIntervalEnum::Interval1m, limit.min(1000))
            .await
            .map_err(|error| error.to_string())?;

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

        let strategy_rows = strategies
            .into_iter()
            .map(|strategy| {
                let result = strategy.generate_order(format!("{}-live", strategy.name()), &klines);
                match result {
                    Some(order) => format!(
                        "<tr><td>{}</td><td>{:?}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                        strategy.name(),
                        order.side,
                        order.price,
                        order.quantity,
                        order.timestamp
                    ),
                    None => format!(
                        "<tr><td>{}</td><td>HOLD</td><td>-</td><td>-</td><td>-</td></tr>",
                        strategy.name()
                    ),
                }
            })
            .collect::<Vec<_>>()
            .join("");

        let trade_rows = trades
            .iter()
            .rev()
            .take(12)
            .map(|trade| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                    trade.price, trade.quantity, trade.timestamp
                )
            })
            .collect::<Vec<_>>()
            .join("");

        let candle_rows = klines
            .iter()
            .rev()
            .take(12)
            .map(|candle| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    candle.start_ts,
                    candle.open,
                    candle.high,
                    candle.low,
                    candle.close,
                    candle.volume
                )
            })
            .collect::<Vec<_>>()
            .join("");

        Ok(render_binance_strategy_page(
            symbol,
            limit,
            book.best_bid.as_ref().map(|level| level.price),
            book.best_ask.as_ref().map(|level| level.price),
            book.spread,
            strategy_rows,
            trade_rows,
            candle_rows,
        ))
    })
}

fn fetch_binance_market_data(symbol: &str, limit: u32) -> Result<BinanceMarketData, String> {
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;

    runtime.block_on(async move {
        let client = BinanceSpotMarketClient::production(100, 100_000_000)
            .map_err(|error| error.to_string())?;
        let book = client
            .fetch_book_snapshot(symbol, 20)
            .await
            .map_err(|error| error.to_string())?;
        let trades = client
            .fetch_recent_trades(symbol, limit.min(1000))
            .await
            .map_err(|error| error.to_string())?;
        let klines = client
            .fetch_klines(symbol, KlinesIntervalEnum::Interval1m, limit.min(1000))
            .await
            .map_err(|error| error.to_string())?;

        Ok(BinanceMarketData {
            symbol: symbol.to_string(),
            limit,
            best_bid: book.best_bid.as_ref().map(|level| level.price),
            best_ask: book.best_ask.as_ref().map(|level| level.price),
            spread: book.spread,
            recent_trades: trades
                .iter()
                .rev()
                .take(12)
                .map(|trade| BinanceTradeRow {
                    price: trade.price,
                    quantity: trade.quantity,
                    timestamp: trade.timestamp,
                })
                .collect(),
            recent_candles: klines
                .iter()
                .rev()
                .take(12)
                .map(|candle| BinanceCandleRow {
                    start_ts: candle.start_ts,
                    open: candle.open,
                    high: candle.high,
                    low: candle.low,
                    close: candle.close,
                    volume: candle.volume,
                })
                .collect(),
        })
    })
}

fn seed_liquidity(matching_engine: &mut MatchingEngine) {
    let seeds = [
        OrderRequest::new("mm-bid-1", Side::Buy, 9_999, 10, 0),
        OrderRequest::new("mm-bid-2", Side::Buy, 9_997, 10, 0),
        OrderRequest::new("mm-ask-1", Side::Sell, 10_001, 10, 0),
        OrderRequest::new("mm-ask-2", Side::Sell, 10_003, 10, 0),
    ];

    for seed in seeds {
        let _ = matching_engine.submit(seed);
    }
}

fn historical_tape() -> Vec<Trade> {
    vec![
        Trade::synthetic("t1", "liq", 10_000, 4, 0),
        Trade::synthetic("t2", "liq", 10_004, 5, 10),
        Trade::synthetic("t3", "liq", 10_006, 3, 20),
        Trade::synthetic("t4", "liq", 10_010, 6, 65),
        Trade::synthetic("t5", "liq", 10_008, 4, 75),
        Trade::synthetic("t6", "liq", 10_003, 7, 130),
        Trade::synthetic("t7", "liq", 9_999, 5, 150),
        Trade::synthetic("t8", "liq", 10_005, 8, 190),
        Trade::synthetic("t9", "liq", 10_012, 4, 250),
    ]
}

fn run_backtest(
    strategy: Box<dyn strategy_engine::Strategy>,
    risk_engine: RiskEngine,
    config: BacktestConfig,
    tape: &[Trade],
) -> BacktestResult {
    let mut engine = BacktestEngine::new(
        strategy,
        risk_engine,
        MatchingEngine::new(),
        KlineGenerator::new(60),
        config,
    );
    engine.run(tape)
}

fn render_binance_strategy_page(
    symbol: &str,
    limit: u32,
    best_bid: Option<i64>,
    best_ask: Option<i64>,
    spread: Option<i64>,
    strategy_rows: String,
    trade_rows: String,
    candle_rows: String,
) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Binance Strategy Observer</title>
  <style>
    :root {{
      --bg: #faf8f5;
      --surface: #ffffff;
      --surface-alt: #f3efe8;
      --ink: #2b2118;
      --muted: #6f6255;
      --primary: #b45309;
      --line: #ded6ca;
      --accent: #059669;
    }}
    * {{ box-sizing: border-box; }}
    body {{ margin: 0; background: var(--bg); color: var(--ink); font-family: "Bahnschrift", "Segoe UI Variable Text", sans-serif; }}
    main {{ max-width: 1240px; margin: 0 auto; padding: 24px 20px 48px; }}
    h1, h2 {{ margin: 0; font-weight: 600; }}
    .topbar {{ display: flex; justify-content: space-between; align-items: baseline; gap: 16px; padding-bottom: 16px; border-bottom: 1px solid var(--line); margin-bottom: 20px; }}
    .subtle {{ color: var(--muted); background: var(--surface-alt); border: 1px solid var(--line); border-radius: 8px; padding: 8px 10px; font-size: 13px; }}
    .grid {{ display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; margin-bottom: 20px; }}
    .panel {{ background: var(--surface); border: 1px solid var(--line); border-radius: 10px; padding: 18px; }}
    .metric strong {{ display: block; color: var(--muted); font-size: 13px; font-weight: 500; margin-bottom: 10px; }}
    .metric span {{ font-size: 28px; line-height: 1; color: var(--primary); }}
    .layout {{ display: grid; grid-template-columns: 0.95fr 1.05fr; gap: 20px; }}
    .stack {{ display: grid; gap: 20px; }}
    .section-head {{ display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }}
    .section-head span {{ color: var(--muted); font-size: 13px; }}
    table {{ width: 100%; border-collapse: collapse; }}
    th, td {{ text-align: left; padding: 10px 8px; border-bottom: 1px solid var(--line); font-size: 14px; }}
    th {{ color: var(--muted); font-weight: 600; }}
    tr:last-child td {{ border-bottom: 0; }}
    a {{ color: var(--accent); text-decoration: none; }}
    @media (max-width: 900px) {{
      .grid, .layout {{ grid-template-columns: 1fr; }}
      .topbar {{ flex-direction: column; align-items: flex-start; }}
    }}
  </style>
</head>
<body>
  <main>
    <header class="topbar">
      <div>
        <h1>Binance Strategy Observer</h1>
        <div class="subtle" style="margin-top:8px;">Use <a href="/binance?symbol=BTCUSDT&limit=30">/binance?symbol=BTCUSDT&limit=30</a> to refresh with another symbol or bar count.</div>
      </div>
      <div class="subtle">symbol={symbol} limit={limit}</div>
    </header>
    <section class="grid">
      <article class="panel metric"><strong>Best Bid</strong><span>{}</span></article>
      <article class="panel metric"><strong>Best Ask</strong><span>{}</span></article>
      <article class="panel metric"><strong>Spread</strong><span>{}</span></article>
    </section>
    <section class="layout">
      <div class="stack">
        <section class="panel">
          <div class="section-head"><h2>Strategy Signals</h2><span>live market snapshot</span></div>
          <table>
            <thead><tr><th>Strategy</th><th>Signal</th><th>Price</th><th>Qty</th><th>Timestamp</th></tr></thead>
            <tbody>{}</tbody>
          </table>
        </section>
        <section class="panel">
          <div class="section-head"><h2>Recent Trades</h2><span>latest public trades</span></div>
          <table>
            <thead><tr><th>Price</th><th>Qty</th><th>Timestamp</th></tr></thead>
            <tbody>{}</tbody>
          </table>
        </section>
      </div>
      <section class="panel">
        <div class="section-head"><h2>Recent 1m Candles</h2><span>latest closed bars</span></div>
        <table>
          <thead><tr><th>Start</th><th>Open</th><th>High</th><th>Low</th><th>Close</th><th>Volume</th></tr></thead>
          <tbody>{}</tbody>
        </table>
      </section>
    </section>
  </main>
</body>
</html>"#,
        fmt_opt(best_bid),
        fmt_opt(best_ask),
        fmt_opt(spread),
        strategy_rows,
        trade_rows,
        candle_rows
    )
}

fn fmt_opt(value: Option<i64>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "-".to_string())
}
