use binance_sdk::spot::rest_api::KlinesIntervalEnum;
use kline_generator::Candle;
use market_data::BinanceSpotMarketClient;
use orderbook::Trade;
use strategy_engine::{
    MeanReversionStrategy, MovingAverageCrossStrategy, Strategy, StrategyConfig,
};
use tokio::runtime::Builder;
use web_ui::{
    BinanceCandleRow, BinanceMarketData, BinanceSignalRow, BinanceTradeRow, DashboardData,
    render_dashboard,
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

pub fn build_binance_dashboard_html(symbol: &str, limit: u32) -> Result<String, String> {
    let overview = load_binance_market_overview(symbol, limit)?;
    let signals = evaluate_binance_strategy_signals(&overview.candles);

    Ok(render_dashboard(&DashboardData {
        title: "Binance Strategy Dashboard",
        market: BinanceMarketData {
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
        },
        signals: signals
            .into_iter()
            .map(|signal| BinanceSignalRow {
                strategy_name: signal.strategy_name,
                signal_side: signal.signal_side,
                order_price: signal.order_price,
                order_quantity: signal.order_quantity,
                order_timestamp: signal.order_timestamp,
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
