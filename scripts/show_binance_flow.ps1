$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot

function Find-LineNumber {
    param(
        [string]$Path,
        [string]$Pattern
    )

    $fullPath = Join-Path $repoRoot $Path
    if (-not (Test-Path $fullPath)) {
        return "missing"
    }

    $match = Select-String -Path $fullPath -Pattern $Pattern | Select-Object -First 1
    if ($null -eq $match) {
        return "?"
    }

    return $match.LineNumber
}

function Show-Step {
    param(
        [string]$Title,
        [string]$Path,
        [string]$Pattern,
        [string]$Description
    )

    $line = Find-LineNumber -Path $Path -Pattern $Pattern
    $location = "${Path}:$line"
    Write-Host ""
    Write-Host $Title -ForegroundColor Cyan
    Write-Host "  $location"
    Write-Host "  $Description"
}

Write-Host "Binance data flow structure" -ForegroundColor Green
Write-Host "repo: $repoRoot"
Write-Host ""
Write-Host "Flow:"
Write-Host "  Browser/CLI -> query parse -> Binance fetch -> strategy signal -> risk -> matching -> fills -> PnL -> HTML/terminal"

Show-Step `
    -Title "1. HTTP entry" `
    -Path "src/bin/web_demo.rs" `
    -Pattern "fn handle_connection" `
    -Description "Reads the incoming GET request, extracts the route and query string, and starts the web flow."

Show-Step `
    -Title "2. Query normalization" `
    -Path "src/lib.rs" `
    -Pattern "pub fn parse_binance_query" `
    -Description "Normalizes symbol and limit so the rest of the flow sees a clean BTCUSDT-style symbol and a valid limit."

Show-Step `
    -Title "3. Dashboard builder" `
    -Path "src/lib.rs" `
    -Pattern "pub fn build_binance_dashboard_html" `
    -Description "Top-level application entry for the web page. This orchestrates market loading, simulated execution, and HTML rendering."

Show-Step `
    -Title "4. Market data fetch" `
    -Path "src/lib.rs" `
    -Pattern "pub fn load_binance_market_overview" `
    -Description "Builds one market overview from Binance depth, recent trades, and klines."

Show-Step `
    -Title "5. Binance depth request" `
    -Path "market-data/src/lib.rs" `
    -Pattern "pub async fn fetch_book_snapshot" `
    -Description "Fetches best bid, best ask, and spread source data from Binance REST."

Show-Step `
    -Title "6. Binance recent trades request" `
    -Path "market-data/src/lib.rs" `
    -Pattern "pub async fn fetch_recent_trades" `
    -Description "Fetches the recent public trades used as market context and mark price input."

Show-Step `
    -Title "7. Binance kline request" `
    -Path "market-data/src/lib.rs" `
    -Pattern "pub async fn fetch_klines" `
    -Description "Fetches recent 1m candles used by the strategies."

Show-Step `
    -Title "8. Strategy signal generation" `
    -Path "src/lib.rs" `
    -Pattern "pub fn evaluate_binance_strategy_signals" `
    -Description "Runs MovingAverageCross and MeanReversion against the Binance candles and turns them into candidate orders."

Show-Step `
    -Title "9. Full execution cycle" `
    -Path "src/lib.rs" `
    -Pattern "pub fn run_binance_execution_cycle" `
    -Description "Turns strategy orders into a local trading loop: seed book, run risk checks, submit to matching, collect fills, update cash/position/PnL."

Show-Step `
    -Title "10. Risk check" `
    -Path "risk-engine/src/lib.rs" `
    -Pattern "pub fn evaluate_with_state" `
    -Description "Checks quantity, notional, price band, and projected position before the order is allowed into matching."

Show-Step `
    -Title "11. Matching engine submit" `
    -Path "matching-engine/src/lib.rs" `
    -Pattern "pub fn submit" `
    -Description "Sends the approved order into the local order book and returns fills plus remaining quantity."

Show-Step `
    -Title "12. Order book matching" `
    -Path "orderbook/src/lib.rs" `
    -Pattern "pub fn process_limit_order" `
    -Description "Applies price-time matching and produces simulated trades."

Show-Step `
    -Title "13. HTML render" `
    -Path "web-ui/src/lib.rs" `
    -Pattern "pub fn render_dashboard" `
    -Description "Renders market data, strategy signals, execution outcomes, fills, and PnL into the final HTML page."

Show-Step `
    -Title "14. CLI market entry" `
    -Path "src/bin/binance_market.rs" `
    -Pattern "fn main" `
    -Description "CLI entry that prints the Binance market overview without running the full HTML path."

Show-Step `
    -Title "15. CLI execution entry" `
    -Path "src/bin/binance_strategy.rs" `
    -Pattern "fn main" `
    -Description "CLI entry that runs the full simulated execution cycle and prints the execution results."

Write-Host ""
Write-Host "Key idea:" -ForegroundColor Yellow
Write-Host "  The page is server-rendered. The browser does one GET, the Rust app fetches Binance data, simulates execution locally, then returns HTML."
