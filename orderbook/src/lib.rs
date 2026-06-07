use std::cmp::min;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Debug)]
pub struct OrderRequest {
    pub id: String,
    pub side: Side,
    pub price: i64,
    pub quantity: u64,
    pub timestamp: u64,
}

impl OrderRequest {
    pub fn new(
        id: impl Into<String>,
        side: Side,
        price: i64,
        quantity: u64,
        timestamp: u64,
    ) -> Self {
        Self {
            id: id.into(),
            side,
            price,
            quantity,
            timestamp,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Trade {
    pub taker_order_id: String,
    pub maker_order_id: String,
    pub price: i64,
    pub quantity: u64,
    pub timestamp: u64,
}

impl Trade {
    pub fn synthetic(
        order_id: impl Into<String>,
        maker_id: impl Into<String>,
        price: i64,
        quantity: u64,
        timestamp: u64,
    ) -> Self {
        Self {
            taker_order_id: order_id.into(),
            maker_order_id: maker_id.into(),
            price,
            quantity,
            timestamp,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceLevel {
    pub price: i64,
    pub quantity: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BookSnapshot {
    pub best_bid: Option<PriceLevel>,
    pub best_ask: Option<PriceLevel>,
    pub spread: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct MatchOutcome {
    pub trades: Vec<Trade>,
    pub open_quantity: u64,
    pub filled_quantity: u64,
    pub snapshot: BookSnapshot,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CancelOutcome {
    pub cancelled: bool,
    pub snapshot: BookSnapshot,
}

#[derive(Clone, Debug)]
struct RestingOrder {
    id: String,
    quantity: u64,
    timestamp: u64,
}

#[derive(Clone, Copy, Debug)]
struct RestingOrderRef {
    side: Side,
    price: i64,
}

#[derive(Default)]
pub struct OrderBook {
    bids: BTreeMap<i64, Vec<RestingOrder>>,
    asks: BTreeMap<i64, Vec<RestingOrder>>,
    index: HashMap<String, RestingOrderRef>,
}

impl OrderBook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mid_price(&self) -> Option<i64> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) => Some((bid.price + ask.price) / 2),
            _ => None,
        }
    }

    pub fn snapshot(&self) -> BookSnapshot {
        let best_bid = self.best_bid();
        let best_ask = self.best_ask();
        let spread = best_bid
            .as_ref()
            .zip(best_ask.as_ref())
            .map(|(bid, ask)| ask.price - bid.price);

        BookSnapshot {
            best_bid,
            best_ask,
            spread,
        }
    }

    pub fn process_limit_order(&mut self, request: OrderRequest) -> MatchOutcome {
        let mut remaining = request.quantity;
        let mut trades = Vec::new();

        match request.side {
            Side::Buy => {
                while remaining > 0 {
                    let best_ask_price = self.asks.keys().next().copied();
                    let Some(price) = best_ask_price else {
                        break;
                    };
                    if price > request.price {
                        break;
                    }

                    let level = self.asks.get_mut(&price).expect("ask level exists");
                    while remaining > 0 && !level.is_empty() {
                        let maker = &mut level[0];
                        let traded_quantity = min(remaining, maker.quantity);
                        maker.quantity -= traded_quantity;
                        remaining -= traded_quantity;
                        trades.push(Trade {
                            taker_order_id: request.id.clone(),
                            maker_order_id: maker.id.clone(),
                            price,
                            quantity: traded_quantity,
                            timestamp: request.timestamp.max(maker.timestamp),
                        });
                        if maker.quantity == 0 {
                            self.index.remove(&maker.id);
                            level.remove(0);
                        }
                    }
                    if level.is_empty() {
                        self.asks.remove(&price);
                    }
                }
                if remaining > 0 {
                    self.bids
                        .entry(request.price)
                        .or_default()
                        .push(RestingOrder {
                            id: request.id.clone(),
                            quantity: remaining,
                            timestamp: request.timestamp,
                        });
                    self.index.insert(
                        request.id,
                        RestingOrderRef {
                            side: Side::Buy,
                            price: request.price,
                        },
                    );
                }
            }
            Side::Sell => {
                while remaining > 0 {
                    let best_bid_price = self.bids.keys().next_back().copied();
                    let Some(price) = best_bid_price else {
                        break;
                    };
                    if price < request.price {
                        break;
                    }

                    let level = self.bids.get_mut(&price).expect("bid level exists");
                    while remaining > 0 && !level.is_empty() {
                        let maker = &mut level[0];
                        let traded_quantity = min(remaining, maker.quantity);
                        maker.quantity -= traded_quantity;
                        remaining -= traded_quantity;
                        trades.push(Trade {
                            taker_order_id: request.id.clone(),
                            maker_order_id: maker.id.clone(),
                            price,
                            quantity: traded_quantity,
                            timestamp: request.timestamp.max(maker.timestamp),
                        });
                        if maker.quantity == 0 {
                            self.index.remove(&maker.id);
                            level.remove(0);
                        }
                    }
                    if level.is_empty() {
                        self.bids.remove(&price);
                    }
                }
                if remaining > 0 {
                    self.asks
                        .entry(request.price)
                        .or_default()
                        .push(RestingOrder {
                            id: request.id.clone(),
                            quantity: remaining,
                            timestamp: request.timestamp,
                        });
                    self.index.insert(
                        request.id,
                        RestingOrderRef {
                            side: Side::Sell,
                            price: request.price,
                        },
                    );
                }
            }
        }

        MatchOutcome {
            filled_quantity: request.quantity - remaining,
            open_quantity: remaining,
            trades,
            snapshot: self.snapshot(),
        }
    }

    pub fn cancel_order(&mut self, order_id: &str) -> CancelOutcome {
        let Some(reference) = self.index.remove(order_id) else {
            return CancelOutcome {
                cancelled: false,
                snapshot: self.snapshot(),
            };
        };

        let book = match reference.side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        };

        if let Some(level) = book.get_mut(&reference.price) {
            if let Some(position) = level.iter().position(|order| order.id == order_id) {
                level.remove(position);
            }
            if level.is_empty() {
                book.remove(&reference.price);
            }
        }

        CancelOutcome {
            cancelled: true,
            snapshot: self.snapshot(),
        }
    }

    fn best_bid(&self) -> Option<PriceLevel> {
        self.bids
            .iter()
            .next_back()
            .map(|(price, orders)| PriceLevel {
                price: *price,
                quantity: orders.iter().map(|order| order.quantity).sum(),
            })
    }

    fn best_ask(&self) -> Option<PriceLevel> {
        self.asks.iter().next().map(|(price, orders)| PriceLevel {
            price: *price,
            quantity: orders.iter().map(|order| order.quantity).sum(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{OrderBook, OrderRequest, Side};

    #[test]
    fn matches_crossing_orders() {
        let mut book = OrderBook::new();
        let _ = book.process_limit_order(OrderRequest::new("ask-1", Side::Sell, 101, 5, 0));
        let outcome = book.process_limit_order(OrderRequest::new("bid-1", Side::Buy, 101, 3, 1));

        assert_eq!(outcome.filled_quantity, 3);
        assert_eq!(outcome.open_quantity, 0);
        assert_eq!(outcome.trades.len(), 1);
        assert_eq!(outcome.snapshot.best_ask.expect("best ask").quantity, 2);
    }

    #[test]
    fn cancels_resting_order() {
        let mut book = OrderBook::new();
        let _ = book.process_limit_order(OrderRequest::new("bid-1", Side::Buy, 100, 3, 0));

        let outcome = book.cancel_order("bid-1");

        assert!(outcome.cancelled);
        assert!(outcome.snapshot.best_bid.is_none());
    }
}
