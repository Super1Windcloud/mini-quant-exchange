# mini-quant-exchange

现在这个项目的页面主流程只保留一条链路：

`HTTP 请求 -> 参数解析 -> Binance REST -> 行情整理 -> 策略信号 -> HTML -> 浏览器`

目标是让你从一次真实请求出发，直观看到数据怎么流到页面上，而不是同时理解本地撮合回放和外部行情接入两套路径。

## 一张图看懂

```text
Browser
  |
  v
GET /?symbol=BTCUSDT&limit=30
  |
  v
src/bin/web_demo.rs
  |
  +--> split_route_and_query
  |
  +--> parse_binance_query
  |      |
  |      +--> normalize_binance_symbol
  |      +--> normalize_binance_limit
  |
  v
build_binance_dashboard_html
  |
  +--> load_binance_market_overview
  |      |
  |      +--> BinanceSpotMarketClient::fetch_book_snapshot
  |      +--> BinanceSpotMarketClient::fetch_recent_trades
  |      +--> BinanceSpotMarketClient::fetch_klines
  |
  +--> evaluate_binance_strategy_signals
  |      |
  |      +--> MovingAverageCrossStrategy
  |      +--> MeanReversionStrategy
  |
  v
web_ui::render_dashboard
  |
  v
HTML
  |
  v
Browser
```

## 入口文件各自做什么

- `src/bin/web_demo.rs`
  监听 HTTP，请求进来后解析 URL，调用共享库生成 HTML，再把结果返回给浏览器。
- `src/lib.rs`
  这是共享拼装层，负责参数标准化、Binance 行情拉取、策略信号生成、dashboard 组装。
- `market-data/src/lib.rs`
  这里封装了 Binance REST API 请求。
- `strategy-engine/src/lib.rs`
  这里定义策略接口和具体策略实现。
- `web-ui/src/lib.rs`
  这里把统一数据结构渲染成最终 HTML。

## 一次请求是怎么走完的

当你访问：

```text
http://127.0.0.1:3000/?symbol=BTCUSDT&limit=30
```

会发生这几步：

1. `web_demo` 收到请求。
2. 它从 URL 里拆出 `route` 和 `query`。
3. `parse_binance_query` 把 `symbol` 和 `limit` 标准化。
4. `build_binance_dashboard_html` 开始组装页面。
5. `load_binance_market_overview` 去 Binance 拉 3 份数据：
   - 深度盘口
   - 最新成交
   - 1m K 线
6. `evaluate_binance_strategy_signals` 用最近 K 线生成策略信号。
7. `web_ui::render_dashboard` 把市场数据和策略信号拼成 HTML。
8. `web_demo` 把 HTML 回给浏览器。

重点是：浏览器不会直接请求 Binance。是 Rust 服务先请求 Binance，再返回已经渲染好的 HTML。

## 现在页面展示的内容

页面只展示 Binance 链路里的结果：

- `symbol`
- `best bid`
- `best ask`
- `spread`
- 最近成交
- 最近 1 分钟 K 线
- 基于这些 K 线生成的策略信号

不再把本地撮合 demo 和回测结果混进同一个页面。

## 常用命令

启动 web 页面：

```bash
just web-demo
```

然后访问：

```text
http://127.0.0.1:3000/
http://127.0.0.1:3000/?symbol=BTCUSDT&limit=30
http://127.0.0.1:3000/binance?symbol=ETHUSDT&limit=50
```

直接生成 dashboard HTML 文件：

```bash
cargo run
```

查看 Binance 行情 CLI：

```bash
just binance-market BTCUSDT 10
```

查看 Binance 行情 + 策略信号 CLI：

```bash
just binance-strategy BTCUSDT 30
```

## 参数规则

`web_demo`、`binance_market`、`binance_strategy` 统一复用同一套参数规则：

- `symbol` 为空时默认 `BTCUSDT`
- `symbol` 会统一转成大写
- `limit` 非法、为空、或为 `0` 时会回退到默认值
- `binance_market` 默认 `limit=10`
- `web_demo` 和 `binance_strategy` 默认 `limit=30`

对应函数在 `src/lib.rs`：

- `normalize_binance_symbol`
- `normalize_binance_limit`
- `parse_binance_query`

## 推荐阅读顺序

如果你是为了理解“为什么页面能显示 Binance 数据”，建议按这个顺序读：

1. `src/bin/web_demo.rs`
2. `src/lib.rs`
3. `market-data/src/lib.rs`
4. `strategy-engine/src/lib.rs`
5. `web-ui/src/lib.rs`

## 保留的模块

workspace 里还保留了 `orderbook`、`matching-engine`、`risk-engine`、`backtest-engine` 等教学模块，但它们不再参与当前页面主流程。

也就是说：

- 代码仓库仍然有这些模块
- 当前 web 页面只走 Binance 这条链路

