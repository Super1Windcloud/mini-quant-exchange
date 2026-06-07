use backtest_engine::BacktestResult;
use market_data::MarketSnapshot;

pub struct BinanceMarketData {
    pub symbol: String,
    pub limit: u32,
    pub best_bid: Option<i64>,
    pub best_ask: Option<i64>,
    pub spread: Option<i64>,
    pub recent_trades: Vec<BinanceTradeRow>,
    pub recent_candles: Vec<BinanceCandleRow>,
}

pub struct BinanceTradeRow {
    pub price: i64,
    pub quantity: u64,
    pub timestamp: u64,
}

pub struct BinanceCandleRow {
    pub start_ts: u64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: u64,
}

pub struct DashboardData<'a> {
    pub title: &'a str,
    pub snapshots: Vec<MarketSnapshot>,
    pub backtests: Vec<BacktestResult>,
    pub binance_market: Option<BinanceMarketData>,
}

pub fn render_dashboard(data: &DashboardData<'_>) -> String {
    let latest = data
        .backtests
        .first()
        .expect("at least one backtest result");

    let snapshot_rows = data
        .snapshots
        .iter()
        .map(|snapshot| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                fmt(snapshot.best_bid),
                fmt(snapshot.best_ask),
                fmt(snapshot.spread),
                fmt(snapshot.last_price),
                fmt(snapshot.last_candle_close)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let backtest_rows = data
        .backtests
        .iter()
        .map(|result| {
            let pnl_class = if result.mark_to_market_pnl >= 0 {
                "positive"
            } else {
                "negative"
            };
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"{}\">{}</td></tr>",
                result.strategy_name,
                result.submitted_orders,
                result.trades_executed,
                result.rejected_orders,
                result.final_position,
                result.fees_paid,
                pnl_class,
                result.mark_to_market_pnl
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let candle_rows = latest
        .closed_candles
        .iter()
        .map(|candle| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                candle.start_ts, candle.open, candle.high, candle.low, candle.close, candle.volume
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let binance_metrics = data
        .binance_market
        .as_ref()
        .map(|market| {
            format!(
                "<section class=\"panel\"><div class=\"section-head\"><h2>Binance Spot</h2><span>{} recent points</span></div><div class=\"summary summary-compact\"><article class=\"panel panel-nested\"><strong>Symbol</strong><span class=\"metric-text\">{}</span></article><article class=\"panel panel-nested\"><strong>Best Bid</strong><span>{}</span></article><article class=\"panel panel-nested\"><strong>Best Ask</strong><span>{}</span></article><article class=\"panel panel-nested\"><strong>Spread</strong><span>{}</span></article></div></section>",
                market.limit,
                market.symbol,
                fmt(market.best_bid),
                fmt(market.best_ask),
                fmt(market.spread)
            )
        })
        .unwrap_or_default();

    let binance_tables = data
        .binance_market
        .as_ref()
        .map(|market| {
            let trade_rows = market
                .recent_trades
                .iter()
                .map(|trade| {
                    format!(
                        "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                        trade.price, trade.quantity, trade.timestamp
                    )
                })
                .collect::<Vec<_>>()
                .join("");

            let candle_rows = market
                .recent_candles
                .iter()
                .map(|candle| {
                    format!(
                        "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                        candle.start_ts,
                        candle.open,
                        candle.high,
                        candle.low,
                        candle.close,
                        candle.volume
                    )
                })
                .collect::<Vec<_>>()
                .join("");

            format!(
                "<div class=\"layout\"><section class=\"panel\"><div class=\"section-head\"><h2>Binance Trades</h2><span>latest public trades</span></div><table><thead><tr><th>Price</th><th>Qty</th><th>Timestamp</th></tr></thead><tbody>{}</tbody></table></section><section class=\"panel\"><div class=\"section-head\"><h2>Binance 1m Candles</h2><span>latest closed bars</span></div><table><thead><tr><th>Start</th><th>Open</th><th>High</th><th>Low</th><th>Close</th><th>Volume</th></tr></thead><tbody>{}</tbody></table></section></div>",
                trade_rows, candle_rows
            )
        })
        .unwrap_or_default();

    let pnl_class = if latest.mark_to_market_pnl >= 0 {
        "positive"
    } else {
        "negative"
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{}</title>
  <style>
    :root {{
      --bg: #faf8f5;
      --surface: #ffffff;
      --surface-alt: #f3efe8;
      --ink: #2b2118;
      --muted: #6f6255;
      --primary: #b45309;
      --accent: #059669;
      --danger: #b91c1c;
      --line: #ded6ca;
    }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0;
      background: var(--bg);
      color: var(--ink);
      font-family: "Bahnschrift", "Segoe UI Variable Text", sans-serif;
    }}
    main {{
      max-width: 1240px;
      margin: 0 auto;
      padding: 24px 20px 48px;
    }}
    h1, h2 {{ margin: 0; font-weight: 600; }}
    p {{ margin: 0; }}
    .topbar {{
      display: flex;
      justify-content: space-between;
      align-items: baseline;
      gap: 16px;
      padding-bottom: 16px;
      border-bottom: 1px solid var(--line);
      margin-bottom: 20px;
    }}
    .topbar p {{
      margin-top: 4px;
      color: var(--muted);
      font-size: 14px;
    }}
    .stack {{
      display: grid;
      gap: 20px;
    }}
    .summary {{
      display: grid;
      grid-template-columns: repeat(4, minmax(0, 1fr));
      gap: 12px;
    }}
    .summary-compact {{
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }}
    .panel {{
      background: var(--surface);
      border: 1px solid var(--line);
      border-radius: 10px;
      padding: 18px;
    }}
    .panel-nested {{
      padding: 14px;
      background: var(--surface-alt);
    }}
    .summary strong {{
      display: block;
      color: var(--muted);
      font-size: 13px;
      font-weight: 500;
      margin-bottom: 10px;
    }}
    .summary span {{
      font-size: 28px;
      line-height: 1;
      color: var(--primary);
    }}
    .metric-text {{
      font-size: 20px;
    }}
    .layout {{
      display: grid;
      grid-template-columns: 1.35fr 0.95fr;
      gap: 20px;
      align-items: start;
    }}
    .section-head {{
      display: flex;
      justify-content: space-between;
      align-items: center;
      margin-bottom: 12px;
    }}
    .section-head span {{
      color: var(--muted);
      font-size: 13px;
    }}
    table {{
      width: 100%;
      border-collapse: collapse;
    }}
    th, td {{
      text-align: left;
      padding: 10px 8px;
      border-bottom: 1px solid var(--line);
      font-size: 14px;
    }}
    th {{
      color: var(--muted);
      font-weight: 600;
    }}
    tr:last-child td {{ border-bottom: 0; }}
    .positive {{ color: var(--accent); }}
    .negative {{ color: var(--danger); }}
    .subtle {{
      color: var(--muted);
      background: var(--surface-alt);
      border: 1px solid var(--line);
      border-radius: 8px;
      padding: 8px 10px;
      font-size: 13px;
    }}
    @media (max-width: 900px) {{
      .summary, .layout {{
        grid-template-columns: 1fr;
      }}
      .topbar {{
        flex-direction: column;
        align-items: flex-start;
      }}
    }}
  </style>
</head>
<body>
  <main>
    <header class="topbar">
      <div>
        <h1>{}</h1>
        <p>Exchange flow, strategy comparison, and replay output in one view.</p>
      </div>
      <div class="subtle">Primary strategy: {}</div>
    </header>
    <section class="stack">
      <div class="summary">
        <article class="panel"><strong>Trades Executed</strong><span>{}</span></article>
        <article class="panel"><strong>Final Position</strong><span>{}</span></article>
        <article class="panel"><strong>Fees Paid</strong><span>{}</span></article>
        <article class="panel"><strong>MTM PnL</strong><span class="{}">{}</span></article>
      </div>
      <div class="layout">
        <section class="panel">
          <div class="section-head"><h2>Strategy Results</h2><span>multi-strategy replay</span></div>
          <table>
            <thead><tr><th>Strategy</th><th>Orders</th><th>Fills</th><th>Rejected</th><th>Position</th><th>Fees</th><th>PnL</th></tr></thead>
            <tbody>{}</tbody>
          </table>
        </section>
        <section class="panel">
          <div class="section-head"><h2>Market Snapshots</h2><span>top-of-book stream</span></div>
          <table>
            <thead><tr><th>Bid</th><th>Ask</th><th>Spread</th><th>Last Trade</th><th>Last Candle</th></tr></thead>
            <tbody>{}</tbody>
          </table>
        </section>
      </div>
      {}
      {}
      <section class="panel">
        <div class="section-head"><h2>Closed Candles</h2><span>generated from the replay tape</span></div>
        <table>
          <thead><tr><th>Start</th><th>Open</th><th>High</th><th>Low</th><th>Close</th><th>Volume</th></tr></thead>
          <tbody>{}</tbody>
        </table>
      </section>
    </section>
  </main>
</body>
</html>"#,
        data.title,
        data.title,
        latest.strategy_name,
        latest.trades_executed,
        latest.final_position,
        latest.fees_paid,
        pnl_class,
        latest.mark_to_market_pnl,
        backtest_rows,
        snapshot_rows,
        binance_metrics,
        binance_tables,
        candle_rows
    )
}

fn fmt(value: Option<i64>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "-".to_string())
}
