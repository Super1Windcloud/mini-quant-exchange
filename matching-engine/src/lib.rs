use orderbook::{BookSnapshot, CancelOutcome, MatchOutcome, OrderBook, OrderRequest};

#[derive(Default)]
pub struct MatchingEngine {
    order_book: OrderBook,
}

#[derive(Clone, Debug)]
pub struct ExecutionReport {
    pub order_id: String,
    pub filled_quantity: u64,
    pub open_quantity: u64,
    pub trades: Vec<orderbook::Trade>,
    pub snapshot: BookSnapshot,
}

impl MatchingEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn submit(&mut self, order: OrderRequest) -> ExecutionReport {
        let order_id = order.id.clone();
        let MatchOutcome {
            filled_quantity,
            open_quantity,
            trades,
            snapshot,
        } = self.order_book.process_limit_order(order);

        ExecutionReport {
            order_id,
            filled_quantity,
            open_quantity,
            trades,
            snapshot,
        }
    }

    pub fn snapshot(&self) -> BookSnapshot {
        self.order_book.snapshot()
    }

    pub fn mid_price(&self) -> Option<i64> {
        self.order_book.mid_price()
    }

    pub fn cancel(&mut self, order_id: &str) -> CancelOutcome {
        self.order_book.cancel_order(order_id)
    }
}
