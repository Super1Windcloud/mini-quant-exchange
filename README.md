# mini-quant-exchange

一个面向学习的量化交易系统最小实现，目标不是“功能很多”，而是把典型量化交易链路拆成可以分别理解、分别运行的模块。

## 你会看到什么

这个仓库现在有两条主流程：

- 本地撮合回放流程：模拟订单进入撮合、生成成交、聚合 K 线、跑策略回测、输出 dashboard
- Binance 行情展示流程：拉取 Binance 盘口/成交/K 线，统一整理后输出到 CLI 和 web-ui

如果你只想先抓住整体，可以先看下面这张图。

## 整体流程图

```text
                    +----------------------+
                    |   Binance REST API   |
                    +----------+-----------+
                               |
                               v
                 +-----------------------------+
                 | market-data::BinanceSpot... |
                 | fetch_book / trades / klines|
                 +--------------+--------------+
                                |
                                v
                 +-----------------------------+
                 | src/lib.rs                  |
                 | load_binance_market_overview|
                 | evaluate_strategy_signals   |
                 | parse_binance_query         |
                 +---+---------------------+---+
                     |                     |
                     |                     |
                     v                     v
       +--------------------------+   +--------------------------+
       | src/bin/binance_market   |   | src/bin/binance_strategy |
       | 打印行情概览             |   | 打印行情 + 策略信号      |
       +--------------------------+   +--------------------------+
                     |
                     |
                     v
          +------------------------------+
          | src/bin/web_demo             |
          | HTTP 路由 /, /binance        |
          +--------------+---------------+
                         |
                         v
          +------------------------------+
          | build_demo_dashboard_with... |
          | 本地 demo + Binance 行情拼装 |
          +--------------+---------------+
                         |
                         v
          +------------------------------+
          | web-ui::render_dashboard     |
          | 生成 HTML                    |
          +--------------+---------------+
                         |
                         v
                    Browser / Web UI


   另一条本地教学链路

   OrderRequest
      |
      v
   risk-engine
      |
      v
   matching-engine
      |
      +--> orderbook
      |
      +--> trades --------> kline-generator -----> Candle
      |
      +--> snapshot -------> market-data --------> MarketSnapshot
      |
      +--> backtest-engine + strategy-engine ----> BacktestResult
```

## 模块说明

- `orderbook`: 订单簿、成交结果、撤单与订单索引
- `matching-engine`: 撮合引擎，对外暴露下单接口
- `kline-generator`: 逐笔成交聚合为 K 线
- `market-data`: 从成交与盘口生成行情快照
- `risk-engine`: 下单前风控校验，并结合持仓限制做预判
- `strategy-engine`: 策略 trait、多策略信号与订单生成
- `backtest-engine`: 回放历史成交，支持手续费、滑点、持仓上限、挂单撤销
- `web-ui`: 把统一数据结构渲染成 HTML dashboard
- `src/lib.rs`: 共享拼装层，负责参数标准化、Binance 行情加载、策略信号生成、dashboard 组装
- `src/main.rs`: 本地教学 demo 入口，生成 `web-ui/demo-dashboard.html`
- `src/bin/web_demo.rs`: 极简 HTTP 服务，返回 dashboard HTML
- `src/bin/binance_market.rs`: Binance 行情 CLI
- `src/bin/binance_strategy.rs`: Binance 行情 + 策略信号 CLI

## 学习顺序

1. 先看 `orderbook`，理解价格优先、时间优先、剩余挂单。
2. 再看 `matching-engine`，理解订单生命周期和成交回报。
3. 再看 `kline-generator` 与 `market-data`，理解逐笔行情如何变成 bar 和 snapshot。
4. 然后看 `risk-engine`，理解下单前限制。
5. 再看 `strategy-engine`，理解“行情 -> 信号 -> 订单”。
6. 再看 `backtest-engine`，理解历史回放与策略验证。
7. 最后看 `src/lib.rs` 与 `web-ui`，理解“共享拼装层 -> HTML 页面”的出口。

## 两条链路怎么工作

### 1. 本地教学 demo

`cargo run` 走的是本地教学链路：

1. 构造几笔示例订单
2. 先经过 `risk-engine`
3. 再进入 `matching-engine`
4. 成交结果送给 `kline-generator`
5. 盘口和成交送给 `market-data`
6. 历史成交带入 `backtest-engine` 和 `strategy-engine`
7. 最后交给 `web-ui` 生成 HTML

你可以把它理解成一个不依赖外部交易所的最小闭环。

### 2. Binance 行情展示

`web_demo`、`binance_market`、`binance_strategy` 走的是统一的 Binance 链路：

1. 先解析参数，统一默认值和兜底逻辑
2. `load_binance_market_overview` 调 Binance REST
3. 拉回盘口、最新成交、1m K 线
4. 整理成统一结构 `BinanceMarketOverview`
5. CLI 直接打印
6. web 入口则继续交给 `build_demo_dashboard_with_binance_html`
7. `web-ui::render_dashboard` 生成最终 HTML

重点是：浏览器不是直接请求 Binance，而是 Rust 服务先拉数据，再把完整 HTML 返回给浏览器。

## 运行

```bash
cargo run
```

会输出：

- 一段 live demo 日志
- 一段带撤单示例的 live demo
- 两个策略的 backtest 对比结果
- `web-ui/demo-dashboard.html` 仪表盘文件

## 常用入口

本地教学 demo：

```bash
cargo run
```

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

查看 Binance 行情 CLI：

```bash
just binance-market BTCUSDT 10
```

查看 Binance 行情 + 策略信号 CLI：

```bash
just binance-strategy BTCUSDT 30
```

## 参数规则

目前 `web_demo`、`binance_market`、`binance_strategy` 已统一复用同一套参数规则：

- `symbol` 为空时默认 `BTCUSDT`
- `symbol` 会统一转成大写
- `limit` 非法、为空、或为 `0` 时会回退到默认值
- `binance_market` 默认 `limit=10`
- `web_demo` 和 `binance_strategy` 默认 `limit=30`

相关逻辑在 [src/lib.rs](A:/Rust_Project/claw_admin_board/src/lib.rs)：

- `normalize_binance_symbol`
- `normalize_binance_limit`
- `parse_binance_query`
- `load_binance_market_overview`

## 第二阶段已完成

- 订单簿支持 `cancel_order`
- 风控支持 projected position 检查
- 回测支持手续费、滑点、最大持仓、陈旧挂单撤销
- 策略已支持 `MovingAverageCross` 与 `MeanReversion`
- dashboard 可展示多策略结果
- web-ui 已可通过本地 HTTP 服务展示 Binance 行情

## 推荐阅读文件

- [market-data/src/lib.rs](A:/Rust_Project/claw_admin_board/market-data/src/lib.rs)
- [strategy-engine/src/lib.rs](A:/Rust_Project/claw_admin_board/strategy-engine/src/lib.rs)
- [src/lib.rs](A:/Rust_Project/claw_admin_board/src/lib.rs)
- [src/bin/web_demo.rs](A:/Rust_Project/claw_admin_board/src/bin/web_demo.rs)
- [web-ui/src/lib.rs](A:/Rust_Project/claw_admin_board/web-ui/src/lib.rs)

## 第三阶段建议

- 给订单簿加市价单、撤单原因、订单状态流转
- 为 `market-data` 增加事件总线和订阅接口
- 把 `strategy-engine` 接入真实因子输入，而不只依赖收盘价
- 为回测增加成交延迟、盘口深度消耗、资金曲线
- 把 `web_demo` 升级成更完整的 Web 服务框架
