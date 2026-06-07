use anyhow::{Context, Result};
use mini_quant_exchange::{
    DEFAULT_BINANCE_LIMIT, build_binance_dashboard_html, parse_binance_query,
};
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Instant;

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
    let started_at = Instant::now();
    let mut buffer = [0_u8; 2048];
    let bytes_read = stream.read(&mut buffer).context("read request")?;
    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let request_line = request.lines().next().unwrap_or_default().to_string();
    let path = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");

    let (route, query) = split_route_and_query(path);
    println!("request start: {}", request_line);

    match route {
        "/" | "/index.html" | "/binance" => {
            let (symbol, limit) = parse_binance_query(query, DEFAULT_BINANCE_LIMIT);
            println!("request params: route={route} symbol={symbol} limit={limit}");
            match build_binance_dashboard_html(&symbol, limit) {
                Ok(body) => {
                    write_response(
                        &mut stream,
                        "200 OK",
                        "text/html; charset=utf-8",
                        body.as_bytes(),
                    )?;
                    println!(
                        "request done: route={route} status=200 symbol={symbol} limit={limit} elapsed_ms={}",
                        started_at.elapsed().as_millis()
                    );
                }
                Err(error) => {
                    let error_text = error.clone();
                    write_response(
                        &mut stream,
                        "500 Internal Server Error",
                        "text/plain; charset=utf-8",
                        error.as_bytes(),
                    )?;
                    println!(
                        "request done: route={route} status=500 symbol={symbol} limit={limit} elapsed_ms={} error={}",
                        started_at.elapsed().as_millis(),
                        error_text
                    );
                }
            }
        }
        "/health" => {
            write_response(&mut stream, "200 OK", "text/plain; charset=utf-8", b"ok")?;
            println!(
                "request done: route={route} status=200 elapsed_ms={}",
                started_at.elapsed().as_millis()
            );
        }
        _ => {
            write_response(
                &mut stream,
                "404 Not Found",
                "text/plain; charset=utf-8",
                b"not found",
            )?;
            println!(
                "request done: route={route} status=404 elapsed_ms={}",
                started_at.elapsed().as_millis()
            );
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
