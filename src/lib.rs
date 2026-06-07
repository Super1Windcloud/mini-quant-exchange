use backtest_engine::{BacktestConfig, BacktestEngine, BacktestResult};
use binance_sdk::spot::rest_api::KlinesIntervalEnum;
use kline_generator::{Candle, KlineGenerator};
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

pub struct BinanceMarketOverview {
    pub symbol: String,
    pub limit: u32,
    pub best_bid: Option<i64>,
    pub best_ask: Option<i64>,
    pub spread: Option<i64>,
    pub trades: Vec<Trade>,
    pub candles: Vec<Candle>,
}

pub struct BinanceStrategySignal {
    pub strategy_name: String,
    pub signal_side: Option<String>,
    pub order_price: Option<i64>,
    pub order_quantity: Option<u64>,
    pub order_timestamp: Option<u64>,
}

pub const DEFAULT_BINANCE_SYMBOL: &str = "BTCUSDT";
pub const DEFAULT_BINANCE_LIMIT: u32 = 30;
pub const DEFAULT_BINANCE_MARKET_LIMIT: u32 = 10;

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

fn fetch_binance_market_data(symbol: &str, limit: u32) -> Result<BinanceMarketData, String> {
    let overview = load_binance_market_overview(symbol, limit)?;

    Ok(BinanceMarketData {
        symbol: overview.symbol,
        limit: overview.limit,
        best_bid: overview.best_bid,
        best_ask: overview.best_ask,
        spread: overview.spread,
        recent_trades: overview
            .trades
            .iter()
            .rev()
            .take(12)
            .map(|trade| BinanceTradeRow {
                price: trade.price,
                quantity: trade.quantity,
                timestamp: trade.timestamp,
            })
            .collect(),
        recent_candles: overview
            .candles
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
}

pub fn load_binance_market_overview(
    symbol: &str,
    limit: u32,
) -> Result<BinanceMarketOverview, String> {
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

        Ok(BinanceMarketOverview {
            symbol: symbol.to_string(),
            limit,
            best_bid: book.best_bid.as_ref().map(|level| level.price),
            best_ask: book.best_ask.as_ref().map(|level| level.price),
            spread: book.spread,
            trades,
            candles: klines,
        })
    })
}

pub fn evaluate_binance_strategy_signals(candles: &[Candle]) -> Vec<BinanceStrategySignal> {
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

    strategies
        .into_iter()
        .map(|strategy| {
            let order = strategy.generate_order(format!("{}-live", strategy.name()), candles);
            BinanceStrategySignal {
                strategy_name: strategy.name().to_string(),
                signal_side: order.as_ref().map(|item| format!("{:?}", item.side)),
                order_price: order.as_ref().map(|item| item.price),
                order_quantity: order.as_ref().map(|item| item.quantity),
                order_timestamp: order.as_ref().map(|item| item.timestamp),
            }
        })
        .collect()
}

pub fn normalize_binance_symbol(symbol: Option<&str>) -> String {
    match symbol.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => value.to_ascii_uppercase(),
        None => DEFAULT_BINANCE_SYMBOL.to_string(),
    }
}

pub fn normalize_binance_limit(limit: Option<&str>, default_limit: u32) -> u32 {
    limit
        .and_then(|raw| raw.trim().parse::<u32>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default_limit)
}

pub fn parse_binance_query(query: &str, default_limit: u32) -> (String, u32) {
    let symbol = normalize_binance_symbol(query_param(query, "symbol"));
    let limit = normalize_binance_limit(query_param(query, "limit"), default_limit);
    (symbol, limit)
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|entry| {
        let (name, value) = entry.split_once('=')?;
        if name == key { Some(value) } else { None }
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
