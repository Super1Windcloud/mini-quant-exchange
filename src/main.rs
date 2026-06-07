use mini_quant_exchange::{
    DEFAULT_BINANCE_LIMIT, DEFAULT_BINANCE_SYMBOL, build_binance_dashboard_html,
};
use std::fs;

fn main() {
    let dashboard = build_binance_dashboard_html(DEFAULT_BINANCE_SYMBOL, DEFAULT_BINANCE_LIMIT)
        .expect("build binance dashboard");
    let dashboard_path = "web-ui/demo-dashboard.html";
    fs::write(dashboard_path, dashboard).expect("write dashboard");
    println!("dashboard written to {dashboard_path}");
}
