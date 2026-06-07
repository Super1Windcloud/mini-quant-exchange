use orderbook::Trade;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candle {
    pub start_ts: u64,
    pub end_ts: u64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: u64,
}

impl Candle {
    fn new(bucket_start: u64, interval_secs: u64, trade: &Trade) -> Self {
        Self {
            start_ts: bucket_start,
            end_ts: bucket_start + interval_secs,
            open: trade.price,
            high: trade.price,
            low: trade.price,
            close: trade.price,
            volume: trade.quantity,
        }
    }

    fn apply_trade(&mut self, trade: &Trade) {
        self.high = self.high.max(trade.price);
        self.low = self.low.min(trade.price);
        self.close = trade.price;
        self.volume += trade.quantity;
    }
}

pub struct KlineGenerator {
    interval_secs: u64,
    current: Option<Candle>,
    closed: Vec<Candle>,
}

impl KlineGenerator {
    pub fn new(interval_secs: u64) -> Self {
        Self {
            interval_secs,
            current: None,
            closed: Vec::new(),
        }
    }

    pub fn on_trade(&mut self, trade: &Trade) -> Option<Candle> {
        let bucket_start = (trade.timestamp / self.interval_secs) * self.interval_secs;

        match self.current.take() {
            Some(mut candle) if candle.start_ts == bucket_start => {
                candle.apply_trade(trade);
                self.current = Some(candle);
                None
            }
            Some(mut candle) => {
                let closed = candle.clone();
                candle = Candle::new(bucket_start, self.interval_secs, trade);
                self.closed.push(closed.clone());
                self.current = Some(candle);
                Some(closed)
            }
            None => {
                self.current = Some(Candle::new(bucket_start, self.interval_secs, trade));
                None
            }
        }
    }

    pub fn finalize(&mut self) -> Option<Candle> {
        let candle = self.current.take()?;
        self.closed.push(candle.clone());
        Some(candle)
    }

    pub fn latest(&self) -> Option<&Candle> {
        self.current.as_ref().or_else(|| self.closed.last())
    }

    pub fn closed(&self) -> &[Candle] {
        &self.closed
    }
}

#[cfg(test)]
mod tests {
    use super::KlineGenerator;
    use orderbook::Trade;

    #[test]
    fn rotates_candles_when_bucket_changes() {
        let mut generator = KlineGenerator::new(60);
        assert!(
            generator
                .on_trade(&Trade::synthetic("1", "m", 100, 1, 0))
                .is_none()
        );
        assert!(
            generator
                .on_trade(&Trade::synthetic("2", "m", 103, 1, 30))
                .is_none()
        );
        let closed = generator
            .on_trade(&Trade::synthetic("3", "m", 99, 1, 61))
            .expect("closed candle");

        assert_eq!(closed.open, 100);
        assert_eq!(closed.high, 103);
        assert_eq!(closed.close, 103);
    }
}
