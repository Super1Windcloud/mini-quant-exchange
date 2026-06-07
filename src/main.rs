use backtest_engine::{BacktestConfig, BacktestEngine, BacktestResult};
use kline_generator::KlineGenerator;
use market_data::MarketDataEngine;
use matching_engine::MatchingEngine;
use orderbook::{OrderRequest, Side, Trade};
use risk_engine::{RiskEngine, RiskLimits};
use std::fs;
use strategy_engine::{MeanReversionStrategy, MovingAverageCrossStrategy, StrategyConfig};
use web_ui::{DashboardData, render_dashboard};

fn main() {
    let mut matching_engine = MatchingEngine::new();
    let risk_engine = RiskEngine::new(RiskLimits {
        max_order_qty: 20,
        max_notional: 60_000,
        price_band_bps: 1_000,
    });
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

    println!("== live demo ==");
    for order in demo_orders {
        match risk_engine.evaluate(&order, matching_engine.mid_price()) {
            Ok(()) => {
                let report = matching_engine.submit(order);
                for trade in &report.trades {
                    if let Some(closed) = kline_generator.on_trade(trade) {
                        println!("closed candle: {:?}", closed);
                    }
                }

                let snapshot = market_data.publish(
                    report.snapshot.clone(),
                    report.trades.last().cloned(),
                    kline_generator.latest().cloned(),
                );

                println!(
                    "order={} filled={} open={} best_bid={:?} best_ask={:?}",
                    report.order_id,
                    report.filled_quantity,
                    report.open_quantity,
                    snapshot.best_bid,
                    snapshot.best_ask
                );
            }
            Err(rejection) => {
                println!("risk rejected {}: {}", order.id, rejection.join("; "));
            }
        }
    }

    let cancel_report = matching_engine.cancel("ext-sell-2");
    println!(
        "cancel ext-sell-2 => cancelled={} best_bid={:?} best_ask={:?}",
        cancel_report.cancelled,
        cancel_report.snapshot.best_bid.map(|level| level.price),
        cancel_report.snapshot.best_ask.map(|level| level.price)
    );

    if let Some(last) = kline_generator.finalize() {
        println!("final candle: {:?}", last);
    }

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

    println!("== backtest ==");
    for result in &backtests {
        println!(
            "strategy={} orders={} fills={} rejected={} fees={} position={} cash={} pnl={}",
            result.strategy_name,
            result.submitted_orders,
            result.trades_executed,
            result.rejected_orders,
            result.fees_paid,
            result.final_position,
            result.final_cash,
            result.mark_to_market_pnl
        );
    }

    let dashboard = render_dashboard(&DashboardData {
        title: "Mini Quant Exchange Demo",
        snapshots: market_data.snapshots().to_vec(),
        backtests: backtests.clone(),
        binance_market: None,
    });
    let dashboard_path = "web-ui/demo-dashboard.html";
    fs::write(dashboard_path, dashboard).expect("write dashboard");
    println!("dashboard written to {dashboard_path}");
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
