use anyhow::{Context, Result};
use mini_quant_exchange::{
    build_binance_strategy_dashboard_html, build_demo_dashboard_html,
    build_demo_dashboard_with_binance_html,
};
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn main() -> Result<()> {
    let addr = env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:3000".to_string());
    let listener = TcpListener::bind(&addr).with_context(|| format!("bind {addr}"))?;

    println!("web demo serving at http://{addr}");
    println!("press Ctrl+C to stop");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(error) = handle_connection(stream) {
                    eprintln!("request error: {error}");
                }
            }
            Err(error) => eprintln!("accept error: {error}"),
        }
    }

    Ok(())
}

fn handle_connection(mut stream: TcpStream) -> Result<()> {
    let mut buffer = [0_u8; 2048];
    let bytes_read = stream.read(&mut buffer).context("read request")?;
    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let path = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");

    let (route, query) = split_route_and_query(path);

    match route {
        "/" | "/index.html" => {
            let symbol = query_param(query, "symbol").unwrap_or("BTCUSDT");
            let limit = query_param(query, "limit")
                .and_then(|raw| raw.parse::<u32>().ok())
                .unwrap_or(30);
            match build_demo_dashboard_with_binance_html(symbol, limit) {
                Ok(body) => write_response(
                    &mut stream,
                    "200 OK",
                    "text/html; charset=utf-8",
                    body.as_bytes(),
                )?,
                Err(_) => {
                    let body = build_demo_dashboard_html();
                    write_response(
                        &mut stream,
                        "200 OK",
                        "text/html; charset=utf-8",
                        body.as_bytes(),
                    )?
                }
            }
        }
        "/binance" => {
            let symbol = query_param(query, "symbol").unwrap_or("BTCUSDT");
            let limit = query_param(query, "limit")
                .and_then(|raw| raw.parse::<u32>().ok())
                .unwrap_or(30);
            match build_binance_strategy_dashboard_html(symbol, limit) {
                Ok(body) => write_response(
                    &mut stream,
                    "200 OK",
                    "text/html; charset=utf-8",
                    body.as_bytes(),
                )?,
                Err(error) => write_response(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/plain; charset=utf-8",
                    error.as_bytes(),
                )?,
            }
        }
        "/health" => {
            write_response(&mut stream, "200 OK", "text/plain; charset=utf-8", b"ok")?;
        }
        _ => {
            write_response(
                &mut stream,
                "404 Not Found",
                "text/plain; charset=utf-8",
                b"not found",
            )?;
        }
    }

    Ok(())
}

fn split_route_and_query(path: &str) -> (&str, &str) {
    match path.split_once('?') {
        Some((route, query)) => (route, query),
        None => (path, ""),
    }
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|entry| {
        let (name, value) = entry.split_once('=')?;
        if name == key { Some(value) } else { None }
    })
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> Result<()> {
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(headers.as_bytes())
        .context("write headers")?;
    stream.write_all(body).context("write body")?;
    stream.flush().context("flush stream")?;
    Ok(())
}
