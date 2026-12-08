//! `bm-server`: serves `AppService::dispatch` as `POST /api/<cmd>` (JSON body = args) on
//! 127.0.0.1 only, so the UI runs in a plain browser (dev, Playwright) against the real
//! backend. Also runs the scheduler. Usage: `bm-server [--port 1421] [--no-scheduler]`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use bm_app::AppService;
use serde_json::{json, Value};

const MAX_BODY: usize = 4 << 20;

/// Browser origins allowed to call the API: the local UI only. Requests without an Origin
/// header (curl, tests) are allowed; a web page from any other site is refused.
fn origin_ok(origin: &str) -> bool {
    [
        "http://localhost:",
        "http://127.0.0.1:",
        "tauri://localhost",
        "http://tauri.localhost",
    ]
    .iter()
    .any(|p| origin.starts_with(p))
}

fn respond(stream: &mut TcpStream, code: u16, body: &str, origin: &str) {
    let reason = match code {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let cors = if origin_ok(origin) {
        format!(
            "Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\n\
             Access-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: content-type\r\n"
        )
    } else {
        String::new()
    };
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         {cors}Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

fn handle(app: &AppService, mut stream: TcpStream) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let mut len = 0usize;
    let mut origin = String::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("origin") {
                origin = v.trim().to_string();
            }
        }
    }
    let o = origin.as_str();
    if !o.is_empty() && !origin_ok(o) {
        return respond(&mut stream, 403, r#"{"error":"origin not allowed"}"#, o);
    }
    if method == "OPTIONS" {
        return respond(&mut stream, 204, "", o);
    }
    if len > MAX_BODY {
        return respond(&mut stream, 413, r#"{"error":"body too large"}"#, o);
    }
    let Some(cmd) = path.strip_prefix("/api/").filter(|_| method == "POST") else {
        return respond(&mut stream, 404, r#"{"error":"use POST /api/<cmd>"}"#, o);
    };
    let mut body = vec![0u8; len];
    if reader.read_exact(&mut body).is_err() {
        return respond(&mut stream, 400, r#"{"error":"short body"}"#, o);
    }
    let args: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(e) => {
                return respond(
                    &mut stream,
                    400,
                    &json!({ "error": e.to_string() }).to_string(),
                    o,
                )
            }
        }
    };
    let out = match app.dispatch(cmd, args) {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    };
    respond(&mut stream, 200, &out.to_string(), o);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port = args
        .iter()
        .position(|a| a == "--port")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(1421);
    let home = bm_app::default_home();
    let app = Arc::new(AppService::open(&home).unwrap_or_else(|e| {
        eprintln!("bm-server: cannot open state in {}: {e}", home.display());
        std::process::exit(1);
    }));
    if !args.iter().any(|a| a == "--no-scheduler") {
        app.start_scheduler();
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| {
        eprintln!("bm-server: cannot bind 127.0.0.1:{port}: {e}");
        std::process::exit(1);
    });
    eprintln!(
        "bm-server: http://127.0.0.1:{port}/api/<cmd>  state: {}",
        home.display()
    );
    for stream in listener.incoming().flatten() {
        let app = Arc::clone(&app);
        std::thread::spawn(move || handle(&app, stream));
    }
}
