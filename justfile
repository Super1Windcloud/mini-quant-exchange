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
