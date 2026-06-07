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

pub struct BinanceSignalRow {
    pub strategy_name: String,
    pub signal_side: Option<String>,
    pub order_price: Option<i64>,
    pub order_quantity: Option<u64>,
    pub order_timestamp: Option<u64>,
}

pub struct DashboardData<'a> {
    pub title: &'a str,
    pub market: BinanceMarketData,
    pub signals: Vec<BinanceSignalRow>,
}

pub fn render_dashboard(data: &DashboardData<'_>) -> String {
    let signal_rows = data
        .signals
        .iter()
        .map(|signal| match signal.signal_side.as_ref() {
            Some(side) => format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                signal.strategy_name,
                side,
                fmt(signal.order_price),
                fmt_u64(signal.order_quantity),
                fmt_u64(signal.order_timestamp)
            ),
            None => format!(
                "<tr><td>{}</td><td>HOLD</td><td>-</td><td>-</td><td>-</td></tr>",
                signal.strategy_name
            ),
        })
        .collect::<Vec<_>>()
        .join("");

    let trade_rows = data
        .market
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

    let candle_rows = data
        .market
        .recent_candles
        .iter()
        .map(|candle| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                candle.start_ts, candle.open, candle.high, candle.low, candle.close, candle.volume
            )
        })
        .collect::<Vec<_>>()
        .join("");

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
    .panel {{
      background: var(--surface);
      border: 1px solid var(--line);
      border-radius: 10px;
      padding: 18px;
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
      grid-template-columns: 1fr 1fr;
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
        <p>One request path: HTTP query -> Binance -> strategy signals -> HTML dashboard.</p>
      </div>
      <div class="subtle">symbol={} limit={}</div>
    </header>
    <section class="stack">
      <div class="summary">
        <article class="panel"><strong>Symbol</strong><span class="metric-text">{}</span></article>
        <article class="panel"><strong>Best Bid</strong><span>{}</span></article>
        <article class="panel"><strong>Best Ask</strong><span>{}</span></article>
        <article class="panel"><strong>Spread</strong><span>{}</span></article>
      </div>
      <section class="panel">
        <div class="section-head"><h2>Strategy Signals</h2><span>generated from recent Binance candles</span></div>
        <table>
          <thead><tr><th>Strategy</th><th>Signal</th><th>Price</th><th>Qty</th><th>Timestamp</th></tr></thead>
          <tbody>{}</tbody>
        </table>
      </section>
      <div class="layout">
        <section class="panel">
          <div class="section-head"><h2>Recent Trades</h2><span>latest public trades</span></div>
          <table>
            <thead><tr><th>Price</th><th>Qty</th><th>Timestamp</th></tr></thead>
            <tbody>{}</tbody>
          </table>
        </section>
        <section class="panel">
          <div class="section-head"><h2>Recent 1m Candles</h2><span>latest closed bars</span></div>
          <table>
            <thead><tr><th>Start</th><th>Open</th><th>High</th><th>Low</th><th>Close</th><th>Volume</th></tr></thead>
            <tbody>{}</tbody>
          </table>
        </section>
      </div>
    </section>
  </main>
</body>
</html>"#,
        data.title,
        data.title,
        data.market.symbol,
        data.market.limit,
        data.market.symbol,
        fmt(data.market.best_bid),
        fmt(data.market.best_ask),
        fmt(data.market.spread),
        signal_rows,
        trade_rows,
        candle_rows
    )
}

fn fmt(value: Option<i64>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn fmt_u64(value: Option<u64>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "-".to_string())
}
