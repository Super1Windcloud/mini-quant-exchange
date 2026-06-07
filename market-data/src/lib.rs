use anyhow::{Context, Result, anyhow};
use binance_sdk::config::ConfigurationRestApi;
use binance_sdk::spot::{
    SpotRestApi,
    rest_api::{
        DepthParams, GetTradesParams, HistoricalTradesResponseInner, KlinesIntervalEnum,
        KlinesItemInner, KlinesParams, RestApi,
    },
};
use kline_generator::Candle;
use orderbook::{BookSnapshot, PriceLevel, Trade};

#[derive(Clone, Debug)]
pub struct MarketSnapshot {
    pub best_bid: Option<i64>,
    pub best_ask: Option<i64>,
    pub spread: Option<i64>,
    pub last_price: Option<i64>,
    pub last_candle_close: Option<i64>,
}

#[derive(Default)]
pub struct MarketDataEngine {
    snapshots: Vec<MarketSnapshot>,
}

pub struct BinanceSpotMarketClient {
    rest_client: RestApi,
    pub price_scale: i64,
    pub quantity_scale: i64,
}

impl BinanceSpotMarketClient {
    pub fn production(price_scale: i64, quantity_scale: i64) -> Result<Self> {
        let config = ConfigurationRestApi::builder()
            .build()
            .context("build binance rest config")?;

        Ok(Self {
            rest_client: SpotRestApi::production(config),
            price_scale,
            quantity_scale,
        })
    }

    pub async fn fetch_recent_trades(&self, symbol: &str, limit: u32) -> Result<Vec<Trade>> {
        let params = GetTradesParams::builder(symbol.to_string())
            .limit(limit as i32)
            .build()
            .context("build recent trades params")?;
        let response = self
            .rest_client
            .get_trades(params)
            .await
            .with_context(|| format!("fetch recent trades for {symbol}"))?;
        let payload = response.data().await.context("decode recent trades")?;

        payload
            .iter()
            .map(|item| self.trade_from_rest_item(item))
            .collect()
    }

    pub async fn fetch_book_snapshot(&self, symbol: &str, limit: u32) -> Result<BookSnapshot> {
        let params = DepthParams::builder(symbol.to_string())
            .limit(limit as i32)
            .build()
            .context("build depth params")?;
        let response = self
            .rest_client
            .depth(params)
            .await
            .with_context(|| format!("fetch depth for {symbol}"))?;
        let payload = response.data().await.context("decode depth")?;

        let best_bid = payload
            .bids
            .as_ref()
            .and_then(|levels| levels.first())
            .map(|level| self.level_from_binance(level))
            .transpose()?;
        let best_ask = payload
            .asks
            .as_ref()
            .and_then(|levels| levels.first())
            .map(|level| self.level_from_binance(level))
            .transpose()?;
        let spread = best_bid
            .as_ref()
            .zip(best_ask.as_ref())
            .map(|(bid, ask)| ask.price - bid.price);

        Ok(BookSnapshot {
            best_bid,
            best_ask,
            spread,
        })
    }

    pub async fn fetch_klines(
        &self,
        symbol: &str,
        interval: KlinesIntervalEnum,
        limit: u32,
    ) -> Result<Vec<Candle>> {
        let params = KlinesParams::builder(symbol.to_string(), interval)
            .limit(limit as i32)
            .build()
            .context("build klines params")?;
        let response = self
            .rest_client
            .klines(params)
            .await
            .with_context(|| format!("fetch klines for {symbol}"))?;
        let payload = response.data().await.context("decode klines")?;

        payload
            .iter()
            .map(|row| self.candle_from_kline_row(row))
            .collect()
    }

    fn trade_from_rest_item(&self, item: &HistoricalTradesResponseInner) -> Result<Trade> {
        Ok(Trade {
            taker_order_id: format!("binance-trade-{}", item.id.unwrap_or_default()),
            maker_order_id: "binance-public".to_string(),
            price: parse_scaled_decimal(
                item.price
                    .as_deref()
                    .ok_or_else(|| anyhow!("missing trade price"))?,
                self.price_scale,
            )?,
            quantity: parse_scaled_decimal(
                item.qty
                    .as_deref()
                    .ok_or_else(|| anyhow!("missing trade qty"))?,
                self.quantity_scale,
            )? as u64,
            timestamp: item.time.unwrap_or_default() as u64,
        })
    }

    fn level_from_binance(&self, level: &[String]) -> Result<PriceLevel> {
        if level.len() < 2 {
            return Err(anyhow!("invalid depth level"));
        }

        Ok(PriceLevel {
            price: parse_scaled_decimal(&level[0], self.price_scale)?,
            quantity: parse_scaled_decimal(&level[1], self.quantity_scale)? as u64,
        })
    }

    fn candle_from_kline_row(&self, row: &[KlinesItemInner]) -> Result<Candle> {
        if row.len() < 8 {
            return Err(anyhow!("invalid kline row"));
        }

        Ok(Candle {
            start_ts: as_i64(&row[0]).context("missing kline open time")? as u64,
            end_ts: as_i64(&row[6]).context("missing kline close time")? as u64,
            open: parse_kline_price(&row[1], self.price_scale)?,
            high: parse_kline_price(&row[2], self.price_scale)?,
            low: parse_kline_price(&row[3], self.price_scale)?,
            close: parse_kline_price(&row[4], self.price_scale)?,
            volume: parse_kline_price(&row[5], self.quantity_scale)? as u64,
        })
    }
}

impl MarketDataEngine {
    pub fn publish(
        &mut self,
        book: BookSnapshot,
        trade: Option<Trade>,
        candle: Option<Candle>,
    ) -> MarketSnapshot {
        let snapshot = MarketSnapshot {
            best_bid: book.best_bid.map(|level| level.price),
            best_ask: book.best_ask.map(|level| level.price),
            spread: book.spread,
            last_price: trade.map(|fill| fill.price),
            last_candle_close: candle.map(|bar| bar.close),
        };
        self.snapshots.push(snapshot.clone());
        snapshot
    }

    pub fn snapshots(&self) -> &[MarketSnapshot] {
        &self.snapshots
    }
}

fn parse_scaled_decimal(raw: &str, scale: i64) -> Result<i64> {
    let value: f64 = raw
        .parse()
        .with_context(|| format!("parse decimal {raw}"))?;
    Ok((value * scale as f64).round() as i64)
}

fn parse_kline_price(value: &KlinesItemInner, scale: i64) -> Result<i64> {
    match value {
        KlinesItemInner::String(text) => parse_scaled_decimal(text, scale),
        KlinesItemInner::Integer(number) => Ok(number.saturating_mul(scale)),
        KlinesItemInner::Other(other) => parse_scaled_decimal(&other.to_string(), scale),
    }
}

fn as_i64(value: &KlinesItemInner) -> Result<i64> {
    match value {
        KlinesItemInner::Integer(number) => Ok(*number),
        KlinesItemInner::String(text) => text
            .parse()
            .with_context(|| format!("parse integer {text}")),
        KlinesItemInner::Other(other) => other
            .as_i64()
            .ok_or_else(|| anyhow!("kline field is not an integer")),
    }
}

#[cfg(test)]
mod tests {
    use super::{as_i64, parse_kline_price, parse_scaled_decimal};
    use binance_sdk::spot::rest_api::KlinesItemInner;

    #[test]
    fn scales_decimal_to_ticks() {
        assert_eq!(parse_scaled_decimal("100.12", 100).expect("scaled"), 10_012);
    }

    #[test]
    fn parses_kline_string_price() {
        let value = KlinesItemInner::String("123.45".to_string());
        assert_eq!(parse_kline_price(&value, 100).expect("price"), 12_345);
    }

    #[test]
    fn parses_kline_integer_timestamp() {
        let value = KlinesItemInner::Integer(1_717_171_717);
        assert_eq!(as_i64(&value).expect("timestamp"), 1_717_171_717);
    }
}
