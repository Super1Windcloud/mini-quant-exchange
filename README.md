# mini-quant-exchange

一个面向学习的量化交易系统最小实现，目标不是“功能很多”，而是把典型量化交易链路拆成可以分别理解、分别运行的模块。

## 架构

- `orderbook`: 订单簿、成交结果、撤单与订单索引
- `matching-engine`: 撮合引擎，对外暴露下单接口
- `kline-generator`: 逐笔成交聚合为 K 线
- `market-data`: 从成交与盘口生成行情快照
- `risk-engine`: 下单前风控校验，并结合持仓限制做预判
- `strategy-engine`: 策略 trait、多策略信号与订单生成
- `backtest-engine`: 回放历史成交，支持手续费、滑点、持仓上限、挂单撤销
- `web-ui`: 输出多策略对比 HTML dashboard
- `src/main.rs`: 把所有模块串成一个可运行 demo

## 学习顺序

1. 先看 `orderbook`，理解价格优先、时间优先、剩余挂单。
2. 再看 `matching-engine`，理解订单生命周期和成交回报。
3. 再看 `kline-generator` 与 `market-data`，理解逐笔行情如何变成 bar 和 snapshot。
4. 然后看 `risk-engine`，理解下单前限制。
5. 再看 `strategy-engine`，理解“行情 -> 信号 -> 订单”。
6. 最后看 `backtest-engine`，理解历史回放与策略验证。

## 运行

```bash
cargo run
```

会输出：

- 一段 live demo 日志
- 一段带撤单示例的 live demo
- 两个策略的 backtest 对比结果
- `web-ui/demo-dashboard.html` 仪表盘文件

## 第二阶段已完成

- 订单簿支持 `cancel_order`
- 风控支持 projected position 检查
- 回测支持手续费、滑点、最大持仓、陈旧挂单撤销
- 策略已支持 `MovingAverageCross` 与 `MeanReversion`
- dashboard 可展示多策略结果

## 第三阶段建议

- 给订单簿加市价单、撤单原因、订单状态流转
- 为 `market-data` 增加事件总线和订阅接口
- 把 `strategy-engine` 接入真实因子输入，而不只依赖收盘价
- 为回测增加成交延迟、盘口深度消耗、资金曲线
- 把 `web-ui` 改成真正的 Web 服务和前后端交互
