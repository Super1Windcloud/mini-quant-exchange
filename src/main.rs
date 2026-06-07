use mini_quant_exchange::{
    DEFAULT_BINANCE_LIMIT, DEFAULT_BINANCE_SYMBOL, build_binance_dashboard_html,
};
use std::fs;

fn main() {
    let dashboard = match build_binance_dashboard_html(
        DEFAULT_BINANCE_SYMBOL,
        DEFAULT_BINANCE_LIMIT,
    ) {
        Ok(html) => html,
        Err(error) => format!(
            "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Binance Dashboard Error</title></head><body><main style=\"max-width:960px;margin:40px auto;font-family:Bahnschrift, sans-serif;\"><h1>Binance Dashboard Error</h1><p>Failed to build dashboard from Binance data.</p><pre>{}</pre></main></body></html>",
            error
        ),
    };
    let dashboard_path = "web-ui/demo-dashboard.html";
    fs::write(dashboard_path, dashboard).expect("write dashboard");
    println!("dashboard written to {dashboard_path}");
}
