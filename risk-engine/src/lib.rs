use orderbook::{OrderRequest, Side};

#[derive(Clone, Copy, Debug)]
pub struct RiskLimits {
    pub max_order_qty: u64,
    pub max_notional: i64,
    pub price_band_bps: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct RiskEngine {
    limits: RiskLimits,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PositionRiskState {
    pub current_position: i64,
    pub max_abs_position: i64,
}

impl RiskEngine {
    pub fn new(limits: RiskLimits) -> Self {
        Self { limits }
    }

    pub fn evaluate(
        &self,
        order: &OrderRequest,
        reference_price: Option<i64>,
    ) -> Result<(), Vec<String>> {
        self.evaluate_with_state(order, reference_price, PositionRiskState::default())
    }

    pub fn evaluate_with_state(
        &self,
        order: &OrderRequest,
        reference_price: Option<i64>,
        position_state: PositionRiskState,
    ) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();

        if order.quantity == 0 {
            errors.push("quantity must be positive".to_string());
        }
        if order.quantity > self.limits.max_order_qty {
            errors.push(format!(
                "quantity {} exceeds max {}",
                order.quantity, self.limits.max_order_qty
            ));
        }

        let notional = order.price.saturating_mul(order.quantity as i64);
        if notional > self.limits.max_notional {
            errors.push(format!(
                "notional {} exceeds max {}",
                notional, self.limits.max_notional
            ));
        }

        if let Some(reference_price) = reference_price {
            let deviation = (order.price - reference_price).abs() * 10_000 / reference_price.max(1);
            if deviation > self.limits.price_band_bps {
                errors.push(format!(
                    "price band {}bps exceeds max {}bps",
                    deviation, self.limits.price_band_bps
                ));
            }
        }

        if position_state.max_abs_position > 0 {
            let projected_position = match order.side {
                Side::Buy => position_state.current_position + order.quantity as i64,
                Side::Sell => position_state.current_position - order.quantity as i64,
            };
            if projected_position.abs() > position_state.max_abs_position {
                errors.push(format!(
                    "projected position {} exceeds max abs position {}",
                    projected_position, position_state.max_abs_position
                ));
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PositionRiskState, RiskEngine, RiskLimits};
    use orderbook::{OrderRequest, Side};

    #[test]
    fn rejects_order_outside_limits() {
        let risk = RiskEngine::new(RiskLimits {
            max_order_qty: 5,
            max_notional: 500,
            price_band_bps: 100,
        });
        let order = OrderRequest::new("1", Side::Buy, 120, 10, 0);

        assert!(risk.evaluate(&order, Some(100)).is_err());
    }

    #[test]
    fn rejects_position_breach() {
        let risk = RiskEngine::new(RiskLimits {
            max_order_qty: 20,
            max_notional: 10_000,
            price_band_bps: 500,
        });
        let order = OrderRequest::new("2", Side::Buy, 100, 4, 0);

        let result = risk.evaluate_with_state(
            &order,
            Some(100),
            PositionRiskState {
                current_position: 3,
                max_abs_position: 5,
            },
        );

        assert!(result.is_err());
    }
}
