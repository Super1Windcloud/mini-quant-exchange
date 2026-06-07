use binance_sdk::spot::rest_api::KlinesIntervalEnum;
use kline_generator::Candle;
use market_data::BinanceSpotMarketClient;
use matching_engine::MatchingEngine;
use orderbook::{BookSnapshot, OrderRequest, Side, Trade};
use risk_engine::{PositionRiskState, RiskEngine, RiskLimits};
use strategy_engine::{
    MeanReversionStrategy, MovingAverageCrossStrategy, Strategy, StrategyConfig,
};
use tokio::runtime::Builder;
use web_ui::{
    BinanceCandleRow, BinanceExecutionFillRow, BinanceExecutionRow, BinanceMarketData,
    BinanceSignalRow, BinanceSummaryMetrics, BinanceTradeRow, DashboardData, render_dashboard,
};

const PRICE_SCALE: i64 = 100;
const QUANTITY_SCALE: i64 = 100_000_000;
const SIMULATED_FEE_BPS: i64 = 10;
const MAX_ABS_POSITION: i64 = 500_000;

pub struct BinanceMarketOverview {
    pub symbol: String,
    pub limit: u32,
    pub book: BookSnapshot,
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

pub struct BinanceExecutionFill {
    pub strategy_name: String,
    pub side: String,
    pub price: i64,
    pub quantity: u64,
    pub fee: i64,
    pub timestamp: u64,
}

pub struct BinanceExecutionOutcome {
    pub strategy_name: String,
    pub signal_side: Option<String>,
    pub requested_price: Option<i64>,
    pub requested_quantity: Option<u64>,
    pub risk_status: String,
    pub execution_status: String,
    pub filled_quantity: u64,
    pub open_quantity: u64,
    pub post_position: i64,
    pub post_cash: i64,
    pub post_pnl: i64,
}

pub struct BinanceExecutionCycle {
    pub market: BinanceMarketOverview,
    pub signals: Vec<BinanceStrategySignal>,
    pub outcomes: Vec<BinanceExecutionOutcome>,
    pub fills: Vec<BinanceExecutionFill>,
    pub submitted_orders: usize,
    pub rejected_orders: usize,
    pub executed_trades: usize,
    pub final_position: i64,
    pub final_cash: i64,
    pub fees_paid: i64,
    pub mark_to_market_pnl: i64,
}

pub const DEFAULT_BINANCE_SYMBOL: &str = "BTCUSDT";
pub const DEFAULT_BINANCE_LIMIT: u32 = 30;
pub const DEFAULT_BINANCE_MARKET_LIMIT: u32 = 10;

pub fn build_binance_dashboard_html(symbol: &str, limit: u32) -> Result<String, String> {
    let cycle = run_binance_execution_cycle(symbol, limit)?;

    Ok(render_dashboard(&DashboardData {
        title: "Binance Execution Dashboard",
        market: BinanceMarketData {
            symbol: cycle.market.symbol.clone(),
            limit: cycle.market.limit,
            best_bid: cycle.market.book.best_bid.as_ref().map(|level| level.price),
            best_bid_quantity: cycle
                .market
                .book
                .best_bid
                .as_ref()
                .map(|level| level.quantity),
            best_ask: cycle.market.book.best_ask.as_ref().map(|level| level.price),
            best_ask_quantity: cycle
                .market
                .book
                .best_ask
                .as_ref()
                .map(|level| level.quantity),
            spread: cycle.market.book.spread,
            recent_trades: cycle
                .market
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
            recent_candles: cycle
                .market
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
        },
        summary: BinanceSummaryMetrics {
            submitted_orders: cycle.submitted_orders,
            rejected_orders: cycle.rejected_orders,
            executed_trades: cycle.executed_trades,
            final_position: cycle.final_position,
            final_cash: cycle.final_cash,
            fees_paid: cycle.fees_paid,
            mark_to_market_pnl: cycle.mark_to_market_pnl,
        },
        signals: cycle
            .signals
            .into_iter()
            .map(|signal| BinanceSignalRow {
                strategy_name: signal.strategy_name,
                signal_side: signal.signal_side,
                order_price: signal.order_price,
                order_quantity: signal.order_quantity,
                order_timestamp: signal.order_timestamp,
            })
            .collect(),
        executions: cycle
            .outcomes
            .into_iter()
            .map(|outcome| BinanceExecutionRow {
                strategy_name: outcome.strategy_name,
                signal_side: outcome.signal_side,
                requested_price: outcome.requested_price,
                requested_quantity: outcome.requested_quantity,
                risk_status: outcome.risk_status,
                execution_status: outcome.execution_status,
                filled_quantity: outcome.filled_quantity,
                open_quantity: outcome.open_quantity,
                post_position: outcome.post_position,
                post_cash: outcome.post_cash,
                post_pnl: outcome.post_pnl,
            })
            .collect(),
        fills: cycle
            .fills
            .into_iter()
            .map(|fill| BinanceExecutionFillRow {
                strategy_name: fill.strategy_name,
                side: fill.side,
                price: fill.price,
                quantity: fill.quantity,
                fee: fill.fee,
                timestamp: fill.timestamp,
            })
            .collect(),
    }))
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
        let client = BinanceSpotMarketClient::production(PRICE_SCALE, QUANTITY_SCALE)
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
            book,
            trades,
            candles: klines,
        })
    })
}

pub fn evaluate_binance_strategy_signals(candles: &[Candle]) -> Vec<BinanceStrategySignal> {
    let config = live_strategy_config();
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

pub fn run_binance_execution_cycle(
    symbol: &str,
    limit: u32,
) -> Result<BinanceExecutionCycle, String> {
    let market = load_binance_market_overview(symbol, limit)?;
    let config = live_strategy_config();
    let strategies: Vec<Box<dyn Strategy>> = vec![
        Box::new(MovingAverageCrossStrategy::new(config)),
        Box::new(MeanReversionStrategy::new(config)),
    ];

    let mut matching = MatchingEngine::new();
    seed_book_from_snapshot(&mut matching, &market.book);

    let mut signals = Vec::new();
    let mut outcomes = Vec::new();
    let mut fills = Vec::new();
    let mut submitted_orders = 0;
    let mut rejected_orders = 0;
    let mut executed_trades = 0;
    let mut current_position = 0_i64;
    let mut cash = 0_i64;
    let mut fees_paid = 0_i64;
    let mark_price = mark_price(&market);
    let risk = RiskEngine::new(risk_limits(mark_price));

    for strategy in strategies {
        let signal_order =
            strategy.generate_order(format!("{}-live", strategy.name()), &market.candles);
        signals.push(BinanceStrategySignal {
            strategy_name: strategy.name().to_string(),
            signal_side: signal_order.as_ref().map(|item| format!("{:?}", item.side)),
            order_price: signal_order.as_ref().map(|item| item.price),
            order_quantity: signal_order.as_ref().map(|item| item.quantity),
            order_timestamp: signal_order.as_ref().map(|item| item.timestamp),
        });

        let Some(mut order) = signal_order else {
            outcomes.push(BinanceExecutionOutcome {
                strategy_name: strategy.name().to_string(),
                signal_side: None,
                requested_price: None,
                requested_quantity: None,
                risk_status: "no_order".to_string(),
                execution_status: "hold".to_string(),
                filled_quantity: 0,
                open_quantity: 0,
                post_position: current_position,
                post_cash: cash,
                post_pnl: cash + current_position * mark_price,
            });
            continue;
        };

        order.price = marketable_price(order.side, order.price, &market.book);
        submitted_orders += 1;

        let reference_price = Some(mark_price);
        let position_state = PositionRiskState {
            current_position,
            max_abs_position: MAX_ABS_POSITION,
        };

        match risk.evaluate_with_state(&order, reference_price, position_state) {
            Ok(()) => {
                let side = order.side;
                let report = matching.submit(order.clone());

                for fill in &report.trades {
                    executed_trades += 1;
                    let fee = compute_fee(fill.price, fill.quantity, SIMULATED_FEE_BPS);
                    fees_paid += fee;
                    match side {
                        Side::Buy => {
                            current_position += fill.quantity as i64;
                            cash -= fill.price * fill.quantity as i64 + fee;
                        }
                        Side::Sell => {
                            current_position -= fill.quantity as i64;
                            cash += fill.price * fill.quantity as i64 - fee;
                        }
                    }
                    fills.push(BinanceExecutionFill {
                        strategy_name: strategy.name().to_string(),
                        side: side_name(side).to_string(),
                        price: fill.price,
                        quantity: fill.quantity,
                        fee,
                        timestamp: fill.timestamp,
                    });
                }

                let execution_status = if report.filled_quantity == 0 && report.open_quantity > 0 {
                    "resting_on_book"
                } else if report.filled_quantity > 0 && report.open_quantity > 0 {
                    "partial_fill"
                } else if report.filled_quantity > 0 {
                    "filled"
                } else {
                    "no_fill"
                };

                if report.open_quantity > 0 {
                    let _ = matching.cancel(&report.order_id);
                }

                outcomes.push(BinanceExecutionOutcome {
                    strategy_name: strategy.name().to_string(),
                    signal_side: Some(side_name(side).to_string()),
                    requested_price: Some(order.price),
                    requested_quantity: Some(order.quantity),
                    risk_status: "passed".to_string(),
                    execution_status: execution_status.to_string(),
                    filled_quantity: report.filled_quantity,
                    open_quantity: report.open_quantity,
                    post_position: current_position,
                    post_cash: cash,
                    post_pnl: cash + current_position * mark_price,
                });
            }
            Err(errors) => {
                rejected_orders += 1;
                outcomes.push(BinanceExecutionOutcome {
                    strategy_name: strategy.name().to_string(),
                    signal_side: Some(side_name(order.side).to_string()),
                    requested_price: Some(order.price),
                    requested_quantity: Some(order.quantity),
                    risk_status: errors.join("; "),
                    execution_status: "rejected".to_string(),
                    filled_quantity: 0,
                    open_quantity: order.quantity,
                    post_position: current_position,
                    post_cash: cash,
                    post_pnl: cash + current_position * mark_price,
                });
            }
        }
    }

    Ok(BinanceExecutionCycle {
        market,
        signals,
        outcomes,
        fills,
        submitted_orders,
        rejected_orders,
        executed_trades,
        final_position: current_position,
        final_cash: cash,
        fees_paid,
        mark_to_market_pnl: cash + current_position * mark_price,
    })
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

fn live_strategy_config() -> StrategyConfig {
    StrategyConfig {
        short_window: 5,
        long_window: 20,
        order_quantity: 100_000,
        price_offset_ticks: 5,
        reversion_threshold_bps: 50,
    }
}

fn risk_limits(mark_price: i64) -> RiskLimits {
    RiskLimits {
        max_order_qty: 10_000_000,
        max_notional: mark_price.saturating_mul(10_000_000),
        price_band_bps: 1_500,
    }
}

fn seed_book_from_snapshot(matching: &mut MatchingEngine, snapshot: &BookSnapshot) {
    if let Some(level) = snapshot.best_bid.as_ref() {
        let _ = matching.submit(OrderRequest::new(
            "binance-bid-liquidity",
            Side::Buy,
            level.price,
            level.quantity.max(100_000),
            0,
        ));
    }
    if let Some(level) = snapshot.best_ask.as_ref() {
        let _ = matching.submit(OrderRequest::new(
            "binance-ask-liquidity",
            Side::Sell,
            level.price,
            level.quantity.max(100_000),
            0,
        ));
    }
}

fn marketable_price(side: Side, requested_price: i64, snapshot: &BookSnapshot) -> i64 {
    match side {
        Side::Buy => snapshot
            .best_ask
            .as_ref()
            .map(|level| requested_price.max(level.price))
            .unwrap_or(requested_price),
        Side::Sell => snapshot
            .best_bid
            .as_ref()
            .map(|level| requested_price.min(level.price))
            .unwrap_or(requested_price),
    }
}

fn mark_price(market: &BinanceMarketOverview) -> i64 {
    market
        .trades
        .last()
        .map(|trade| trade.price)
        .or_else(|| market.candles.last().map(|candle| candle.close))
        .or_else(|| {
            market
                .book
                .best_bid
                .as_ref()
                .zip(market.book.best_ask.as_ref())
                .map(|(bid, ask)| (bid.price + ask.price) / 2)
        })
        .unwrap_or_default()
}

fn compute_fee(price: i64, quantity: u64, fee_bps: i64) -> i64 {
    price
        .saturating_mul(quantity as i64)
        .saturating_mul(fee_bps)
        / 10_000
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Buy => "Buy",
        Side::Sell => "Sell",
    }
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|entry| {
        let (name, value) = entry.split_once('=')?;
        if name == key { Some(value) } else { None }
    })
}
