default:
    cargo run

check:
    cargo check --workspace

test:
    cargo test --workspace

binance-market symbol="BTCUSDT" limit="10":
    cargo run --bin binance_market -- {{symbol}} {{limit}}

binance-market-release symbol="BTCUSDT" limit="10":
    cargo run --release --bin binance_market -- {{symbol}} {{limit}}

binance-strategy symbol="BTCUSDT" limit="30":
    cargo run --bin binance_strategy -- {{symbol}} {{limit}}

binance-strategy-release symbol="BTCUSDT" limit="30":
    cargo run --release --bin binance_strategy -- {{symbol}} {{limit}}

web addr="127.0.0.1:3000":
    cargo run --bin web_demo -- {{addr}}

web-demo-release addr="127.0.0.1:3000":
    cargo run --release --bin web_demo -- {{addr}}

web-demo-binance addr="127.0.0.1:3000":
    cargo run --bin web_demo -- {{addr}}

show-binance-flow:
    powershell -ExecutionPolicy Bypass -File scripts/show_binance_flow.ps1
