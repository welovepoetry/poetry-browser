use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use tiny_http::{Header, Method, Request, Response, Server};
use tauri::{AppHandle, Manager};

use crate::browser;
use crate::state::AppState;

pub type TokenMap = Arc<Mutex<HashMap<u64, String>>>;

#[derive(Debug, Deserialize)]
struct Envelope {
    tab_id: u64,
    token: String,
    kind: String,
    #[serde(default)]
    payload: Value,
}

pub fn start(app: AppHandle) -> (u16, TokenMap) {
    let tokens: TokenMap = Arc::new(Mutex::new(HashMap::new()));
    let server = match Server::http(("127.0.0.1", 0)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("poetry bridge failed to bind: {e}");
            return (0, tokens);
        }
    };
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(0);
    let thread_tokens = Arc::clone(&tokens);
    let active = Arc::new(AtomicUsize::new(0));
    let _ = thread::Builder::new()
        .name("poetry-page-bridge".into())
        .spawn(move || {
            for request in server.incoming_requests() {
                if active.fetch_add(1, Ordering::SeqCst) >= 32 {
                    active.fetch_sub(1, Ordering::SeqCst);
                    respond(request, 429, json!({"error": "too many bridge requests"}).to_string());
                    continue;
                }
                let app = app.clone();
                let tokens = Arc::clone(&thread_tokens);
                let active = Arc::clone(&active);
                let _ = thread::Builder::new()
                    .name("poetry-bridge-req".into())
                    .spawn(move || {
                        let _ = handle(app, tokens, request);
                        active.fetch_sub(1, Ordering::SeqCst);
                    });
            }
        });
    (port, tokens)
}

fn cors_headers() -> Vec<Header> {
    vec![
        Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap(),
        Header::from_bytes(&b"Access-Control-Allow-Methods"[..], &b"GET, POST, OPTIONS"[..]).unwrap(),
        Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"content-type"[..]).unwrap(),
        Header::from_bytes(&b"Access-Control-Allow-Private-Network"[..], &b"true"[..]).unwrap(),
        Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap(),
    ]
}

fn respond(request: Request, status: u16, body: String) {
    let mut response = Response::from_string(body).with_status_code(status);
    for header in cors_headers() {
        response.add_header(header);
    }
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
        response.add_header(header);
    }
    let _ = request.respond(response);
}

fn handle(app: AppHandle, tokens: TokenMap, mut request: Request) -> anyhow::Result<()> {
    if request.method() == &Method::Options {
        let mut response = Response::empty(204);
        for header in cors_headers() {
            response.add_header(header);
        }
        let _ = request.respond(response);
        return Ok(());
    }

    let path = request.url().split('?').next().unwrap_or("/").to_string();
    if path == "/health" {
        respond(request, 200, json!({"ok": true, "app": "poetry"}).to_string());
        return Ok(());
    }
    if request.method() != &Method::Post {
        respond(request, 405, json!({"error": "method not allowed"}).to_string());
        return Ok(());
    }

    let mut body = String::new();
    let _ = request
        .as_reader()
        .take(262_144)
        .read_to_string(&mut body);
    let envelope: Envelope = match serde_json::from_str(&body) {
        Ok(e) => e,
        Err(_) => {
            respond(request, 400, json!({"error": "bad json"}).to_string());
            return Ok(());
        }
    };
    let valid = tokens
        .lock()
        .map(|t| t.get(&envelope.tab_id).map(|v| v == &envelope.token).unwrap_or(false))
        .unwrap_or(false);
    if !valid {
        respond(request, 403, json!({"error": "bad tab token"}).to_string());
        return Ok(());
    }

    if path == "/classes" {
        let state = match app.try_state::<AppState>() {
            Some(s) => s,
            None => {
                respond(request, 503, json!({"error": "not ready"}).to_string());
                return Ok(());
            }
        };
        let url = envelope.payload.get("url").and_then(|v| v.as_str()).unwrap_or("");
        let classes = string_list(&envelope.payload, "classes");
        let ids = string_list(&envelope.payload, "ids");
        let css = state.shields.generic_css(url, &classes, &ids);
        respond(request, 200, json!({"css": css}).to_string());
        return Ok(());
    }

    if path != "/event" {
        respond(request, 404, json!({"error": "not found"}).to_string());
        return Ok(());
    }

    let result = browser::on_page_event(
        &app,
        envelope.tab_id,
        &envelope.kind,
        envelope.payload.clone(),
    );
    match result {
        Ok(()) => respond(request, 200, json!({"ok": true}).to_string()),
        Err(e) => respond(request, 200, json!({"ok": false, "error": e}).to_string()),
    }
    Ok(())
}

fn string_list(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|v| v.as_str())
                .take(800)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default()
}
