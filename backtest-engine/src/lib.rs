use kline_generator::{Candle, KlineGenerator};
use matching_engine::MatchingEngine;
use orderbook::{OrderRequest, Side, Trade};
use risk_engine::{PositionRiskState, RiskEngine};
use strategy_engine::Strategy;

#[derive(Clone, Debug)]
pub struct BacktestResult {
    pub strategy_name: String,
    pub trades_executed: usize,
    pub submitted_orders: usize,
    pub rejected_orders: usize,
    pub final_position: i64,
    pub final_cash: i64,
    pub fees_paid: i64,
    pub mark_to_market_pnl: i64,
    pub closed_candles: Vec<Candle>,
}

#[derive(Clone, Copy, Debug)]
pub struct BacktestConfig {
    pub initial_cash: i64,
    pub fee_bps: i64,
    pub slippage_ticks: i64,
    pub max_abs_position: i64,
    pub cancel_stale_quotes: bool,
}

pub struct BacktestEngine {
    strategy: Box<dyn Strategy>,
    risk: RiskEngine,
    matching: MatchingEngine,
    kline: KlineGenerator,
    config: BacktestConfig,
    cash: i64,
    position: i64,
    order_seq: u64,
    executions: usize,
    submitted_orders: usize,
    rejected_orders: usize,
    fees_paid: i64,
    live_orders: Vec<String>,
}

impl BacktestEngine {
    pub fn new(
        strategy: Box<dyn Strategy>,
        risk: RiskEngine,
        matching: MatchingEngine,
        kline: KlineGenerator,
        config: BacktestConfig,
    ) -> Self {
        Self {
            strategy,
            risk,
            matching,
            kline,
            config,
            cash: config.initial_cash,
            position: 0,
            order_seq: 0,
            executions: 0,
            submitted_orders: 0,
            rejected_orders: 0,
            fees_paid: 0,
            live_orders: Vec::new(),
        }
    }

    pub fn run(&mut self, tape: &[Trade]) -> BacktestResult {
        for trade in tape {
            self.seed_liquidity(trade.price, trade.timestamp);

            if let Some(closed) = self.kline.on_trade(trade) {
                self.on_closed_candle(closed);
            }
        }

        if let Some(closed) = self.kline.finalize() {
            self.on_closed_candle(closed);
        }

        let last_price = tape.last().map(|trade| trade.price).unwrap_or_default();
        BacktestResult {
            strategy_name: self.strategy.name().to_string(),
            trades_executed: self.executions,
            submitted_orders: self.submitted_orders,
            rejected_orders: self.rejected_orders,
            final_position: self.position,
            final_cash: self.cash,
            fees_paid: self.fees_paid,
            mark_to_market_pnl: self.cash + self.position * last_price,
            closed_candles: self.kline.closed().to_vec(),
        }
    }

    fn on_closed_candle(&mut self, candle: Candle) {
        if self.config.cancel_stale_quotes {
            self.cancel_all_live_orders();
        }

        let Some(mut order) = self
            .strategy
            .generate_order(format!("strat-{}", self.order_seq), self.kline.closed())
        else {
            return;
        };
        self.order_seq += 1;
        self.submitted_orders += 1;
        order.price = apply_slippage(order.side, order.price, self.config.slippage_ticks);

        let position_state = PositionRiskState {
            current_position: self.position,
            max_abs_position: self.config.max_abs_position,
        };
        if self
            .risk
            .evaluate_with_state(&order, Some(candle.close), position_state)
            .is_err()
        {
            self.rejected_orders += 1;
            return;
        }

        let side = order.side;
        let report = self.matching.submit(order);
        if report.open_quantity > 0 {
            self.live_orders.push(report.order_id.clone());
        }
        for fill in report.trades {
            self.apply_fill(&fill, side);
        }
    }

    fn apply_fill(&mut self, fill: &Trade, side: Side) {
        self.executions += 1;
        let notional = fill.price * fill.quantity as i64;
        let fee = notional * self.config.fee_bps / 10_000;
        self.fees_paid += fee;

        match side {
            Side::Buy => {
                self.position += fill.quantity as i64;
                self.cash -= notional + fee;
            }
            Side::Sell => {
                self.position -= fill.quantity as i64;
                self.cash += notional - fee;
            }
        }
    }

    fn seed_liquidity(&mut self, reference_price: i64, timestamp: u64) {
        let passive_orders = [
            OrderRequest::new(
                format!("lp-bid-{}-{}", timestamp, self.order_seq),
                Side::Buy,
                reference_price - 1,
                50,
                timestamp,
            ),
            OrderRequest::new(
                format!("lp-ask-{}-{}", timestamp, self.order_seq),
                Side::Sell,
                reference_price + 1,
                50,
                timestamp,
            ),
        ];

        for order in passive_orders {
            let _ = self.matching.submit(order);
        }
    }

    fn cancel_all_live_orders(&mut self) {
        let live_orders = std::mem::take(&mut self.live_orders);
        for order_id in live_orders {
            let _ = self.matching.cancel(&order_id);
        }
    }
}

fn apply_slippage(side: Side, price: i64, slippage_ticks: i64) -> i64 {
    match side {
        Side::Buy => price + slippage_ticks,
        Side::Sell => price - slippage_ticks,
    }
}

#[cfg(test)]
mod tests {
    use super::{BacktestConfig, BacktestEngine};
    use kline_generator::KlineGenerator;
    use matching_engine::MatchingEngine;
    use orderbook::Trade;
    use risk_engine::{RiskEngine, RiskLimits};
    use strategy_engine::{MovingAverageCrossStrategy, StrategyConfig};

    #[test]
    fn backtest_tracks_fees_and_orders() {
        let strategy = Box::new(MovingAverageCrossStrategy::new(StrategyConfig {
            short_window: 2,
            long_window: 3,
            order_quantity: 2,
            price_offset_ticks: 1,
            reversion_threshold_bps: 100,
        }));
        let risk = RiskEngine::new(RiskLimits {
            max_order_qty: 10,
            max_notional: 100_000,
            price_band_bps: 1_000,
        });
        let tape = vec![
            Trade::synthetic("t1", "liq", 100, 5, 0),
            Trade::synthetic("t2", "liq", 101, 5, 61),
            Trade::synthetic("t3", "liq", 103, 5, 121),
            Trade::synthetic("t4", "liq", 105, 5, 181),
        ];

        let mut engine = BacktestEngine::new(
            strategy,
            risk,
            MatchingEngine::new(),
            KlineGenerator::new(60),
            BacktestConfig {
                initial_cash: 10_000,
                fee_bps: 10,
                slippage_ticks: 1,
                max_abs_position: 10,
                cancel_stale_quotes: true,
            },
        );

        let result = engine.run(&tape);

        assert!(result.submitted_orders >= result.trades_executed);
        assert!(result.fees_paid >= 0);
    }
}
