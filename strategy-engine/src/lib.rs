use kline_generator::Candle;
use orderbook::{OrderRequest, Side};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Signal {
    Buy,
    Sell,
    Hold,
}

#[derive(Clone, Copy, Debug)]
pub struct StrategyConfig {
    pub short_window: usize,
    pub long_window: usize,
    pub order_quantity: u64,
    pub price_offset_ticks: i64,
    pub reversion_threshold_bps: i64,
}

pub trait Strategy {
    fn name(&self) -> &'static str;
    fn generate_order(&self, order_id: String, candles: &[Candle]) -> Option<OrderRequest>;
}

#[derive(Clone, Copy, Debug)]
pub struct MovingAverageCrossStrategy {
    config: StrategyConfig,
}

impl MovingAverageCrossStrategy {
    pub fn new(config: StrategyConfig) -> Self {
        Self { config }
    }

    pub fn evaluate_signal(&self, candles: &[Candle]) -> Signal {
        if candles.len() < self.config.long_window {
            return Signal::Hold;
        }

        let short = average_close(&candles[candles.len() - self.config.short_window..]);
        let long = average_close(&candles[candles.len() - self.config.long_window..]);

        if short > long {
            Signal::Buy
        } else if short < long {
            Signal::Sell
        } else {
            Signal::Hold
        }
    }

    pub fn build_order(
        &self,
        order_id: impl Into<String>,
        timestamp: u64,
        reference_price: i64,
        signal: Signal,
    ) -> Option<OrderRequest> {
        match signal {
            Signal::Buy => Some(OrderRequest::new(
                order_id,
                Side::Buy,
                reference_price + self.config.price_offset_ticks,
                self.config.order_quantity,
                timestamp,
            )),
            Signal::Sell => Some(OrderRequest::new(
                order_id,
                Side::Sell,
                reference_price - self.config.price_offset_ticks,
                self.config.order_quantity,
                timestamp,
            )),
            Signal::Hold => None,
        }
    }
}

impl Strategy for MovingAverageCrossStrategy {
    fn name(&self) -> &'static str {
        "MovingAverageCross"
    }

    fn generate_order(&self, order_id: String, candles: &[Candle]) -> Option<OrderRequest> {
        let last = candles.last()?;
        let signal = self.evaluate_signal(candles);
        self.build_order(order_id, last.end_ts, last.close, signal)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MeanReversionStrategy {
    config: StrategyConfig,
}

impl MeanReversionStrategy {
    pub fn new(config: StrategyConfig) -> Self {
        Self { config }
    }
}

impl Strategy for MeanReversionStrategy {
    fn name(&self) -> &'static str {
        "MeanReversion"
    }

    fn generate_order(&self, order_id: String, candles: &[Candle]) -> Option<OrderRequest> {
        if candles.len() < self.config.long_window {
            return None;
        }

        let last = candles.last()?;
        let anchor = average_close(&candles[candles.len() - self.config.long_window..]);
        let deviation_bps = (last.close - anchor) * 10_000 / anchor.max(1);

        if deviation_bps >= self.config.reversion_threshold_bps {
            Some(OrderRequest::new(
                order_id,
                Side::Sell,
                last.close - self.config.price_offset_ticks,
                self.config.order_quantity,
                last.end_ts,
            ))
        } else if deviation_bps <= -self.config.reversion_threshold_bps {
            Some(OrderRequest::new(
                order_id,
                Side::Buy,
                last.close + self.config.price_offset_ticks,
                self.config.order_quantity,
                last.end_ts,
            ))
        } else {
            None
        }
    }
}

fn average_close(window: &[Candle]) -> i64 {
    let sum: i64 = window.iter().map(|candle| candle.close).sum();
    sum / window.len() as i64
}

#[cfg(test)]
mod tests {
    use super::{MeanReversionStrategy, MovingAverageCrossStrategy, Strategy, StrategyConfig};
    use kline_generator::Candle;

    fn candle(close: i64, end_ts: u64) -> Candle {
        Candle {
            start_ts: end_ts - 60,
            end_ts,
            open: close,
            high: close,
            low: close,
            close,
            volume: 1,
        }
    }

    #[test]
    fn moving_average_strategy_emits_buy() {
        let strategy = MovingAverageCrossStrategy::new(StrategyConfig {
            short_window: 2,
            long_window: 3,
            order_quantity: 1,
            price_offset_ticks: 1,
            reversion_threshold_bps: 50,
        });
        let candles = vec![candle(100, 60), candle(102, 120), candle(105, 180)];

        let order = strategy
            .generate_order("o1".to_string(), &candles)
            .expect("order");

        assert_eq!(order.price, 106);
    }

    #[test]
    fn mean_reversion_emits_sell_when_price_stretched() {
        let strategy = MeanReversionStrategy::new(StrategyConfig {
            short_window: 2,
            long_window: 3,
            order_quantity: 1,
            price_offset_ticks: 1,
            reversion_threshold_bps: 100,
        });
        let candles = vec![candle(100, 60), candle(100, 120), candle(103, 180)];

        let order = strategy
            .generate_order("o1".to_string(), &candles)
            .expect("order");

        assert_eq!(order.price, 102);
    }
}
