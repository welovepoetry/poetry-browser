mod bridge;
mod browser;
mod commands;
mod extensions;
mod model;
mod page;
mod shields;
mod state;
mod vault;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, AppHandle, LogicalPosition, LogicalSize,
    Emitter, Manager, WebviewUrl, WindowEvent,
};

use bridge::TokenMap;
use browser::Browser;
use extensions::Extensions;
use model::{ensure_dirs, log_line, random_hex, History, Settings, SessionFile};
use shields::Shields;
use state::AppState;
use vault::Vault;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let selftest = std::env::args().any(|a| a == "--selftest");
    let smoke = std::env::args().any(|a| a == "--smoke");
    tauri::Builder::default()
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let profile = resolve_profile(&app_handle)?;
            ensure_dirs(&profile)?;
            let settings = Settings::load(&profile);
            settings.save(&profile)?;
            let session = SessionFile::load(&profile);
            let history = History::load(&profile);
            let bookmarks = model::Bookmarks::load(&profile);
            let extensions = Extensions::load(&profile);
            let extension_rules = extensions.rules();
            let shields = Shields::new(&profile, &settings, &extension_rules);
            let proxy_port = if settings.proxy_enabled {
                match shields.start_proxy() {
                    Ok(port) => Some(port),
                    Err(e) => {
                        log_line(&profile, &format!("shield proxy failed: {e}"));
                        None
                    }
                }
            } else {
                None
            };
            let (bridge_port, bridge_tokens): (u16, TokenMap) = bridge::start(app_handle.clone());
            let ui_token = random_hex(24);
            let vault = Vault::new(profile.join("vault.pvlt"), settings.autolock_minutes);
            let browser_state = Browser::from_session(session);
            let state = AppState::new(
                profile.clone(),
                ui_token.clone(),
                bridge_port,
                bridge_tokens,
                proxy_port,
                settings,
                browser_state,
                history,
                bookmarks,
                vault,
                extensions,
                Arc::clone(&shields),
            );
            app.manage(state);
            let _ = app.asset_protocol_scope().allow_directory(profile.join("wallpapers"), true);
            log_line(&profile, "Poetry starting");

            create_window(app, &ui_token)?;
            {
                let state = app.state::<AppState>();
                browser::startup(&app_handle, &state);
            }
            if selftest {
                start_selftest(app_handle.clone());
            } else if smoke {
                start_smoke(app_handle.clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![poetry, page_event])
        .on_window_event(|window, event| match event {
            WindowEvent::Resized(_) => {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    browser::apply_layout(window.app_handle(), &state, false);
                    let maximized = window.is_maximized().unwrap_or(false);
                    if state.maximized.swap(maximized, std::sync::atomic::Ordering::SeqCst)
                        != maximized
                    {
                        let _ = window.app_handle().emit_to(
                            "chrome",
                            "poetry-window-state",
                            json!({ "maximized": maximized }),
                        );
                    }
                }
            }
            WindowEvent::Focused(focused) => {
                let _ = window.app_handle().emit_to(
                    "chrome",
                    "poetry-window-focus",
                    json!({ "focused": *focused }),
                );
            }
            WindowEvent::CloseRequested { .. } => {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    state.save_session();
                    state.save_settings();
                    state.save_history();
                    state.save_bookmarks();
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running Poetry");
}

#[cfg(windows)]
fn style_frameless_window(window: &tauri::Window) {
    use std::ffi::c_void;

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = hwnd.0 as *mut c_void;
    // Windows 11 rounds the otherwise square frameless corner; Windows 10
    // ignores the attribute.
    let corner: u32 = 2; // DWMWCP_ROUND
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, 33, &corner as *const u32 as *const c_void, 4);
    }
}

fn resolve_profile(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Ok(path) = std::env::var("POETRY_PROFILE") {
        let path = PathBuf::from(path);
        std::fs::create_dir_all(&path)?;
        return Ok(path);
    }
    let path = app.path().app_data_dir()?;
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

fn create_window(app: &mut tauri::App, ui_token: &str) -> Result<(), Box<dyn std::error::Error>> {
    let window = WindowBuilder::new(app, "main")
        .title("Poetry")
        .inner_size(1440.0, 900.0)
        .min_inner_size(1000.0, 650.0)
        .decorations(false)
        // Tauri's shadowed frameless path only exposes the top edge to resizing;
        // the shadowless path keeps all four edges. Corners are restored below.
        .shadow(false)
        .center()
        .build()?;
    #[cfg(windows)]
    style_frameless_window(&window);

    let size = window.inner_size()?;
    let scale = window.scale_factor()?;
    let width = size.width as f64 / scale;
    let height = size.height as f64 / scale;
    let token = serde_json::to_string(ui_token)?;
    let init = format!(
        "window.__POETRY_TOKEN__ = {token}; window.__POETRY_DESKTOP__ = true; window.__POETRY_VERSION__ = {};",
        serde_json::to_string(model::VERSION)?
    );
    let _chrome = window.add_child(
        WebviewBuilder::new("chrome", WebviewUrl::App("index.html".into()))
            .initialization_script(init),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(width.max(1.0), height.max(1.0)),
    )?;
    // The multiwebview path skips Tauri's undecorated resize border at window
    // creation. Re-applying the frameless style attaches it above the chrome.
    let _ = window.set_decorations(false);
    let _ = window.set_focus();
    Ok(())
}

#[tauri::command]
fn poetry(
    app: AppHandle,
    state: tauri::State<AppState>,
    cmd: String,
    args: Value,
    token: String,
) -> Result<Value, String> {
    if token != state.ui_token {
        return Err("unauthorized".into());
    }
    commands::handle(&app, &state, &cmd, &args)
}

#[tauri::command]
fn page_event(
    app: AppHandle,
    state: tauri::State<AppState>,
    tab_id: u64,
    token: String,
    kind: String,
    payload: Value,
) -> Result<Value, String> {
    if !state.page_token_ok(tab_id, &token) {
        return Err("unauthorized".into());
    }
    if kind == "classes" {
        let url = payload
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let classes = string_list(&payload, "classes");
        let ids = string_list(&payload, "ids");
        let css = state.shields.generic_css(url, &classes, &ids);
        return Ok(json!({ "css": css }));
    }
    browser::on_page_event(&app, tab_id, &kind, payload)?;
    Ok(json!({}))
}

fn string_list(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|v| v.as_str())
                .take(900)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn start_smoke(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(1600));
        let state = app.state::<AppState>();
        let profile = state.profile.clone();
        struct SmokeSite {
            url: &'static str,
            host: &'static str,
            title: &'static str,
            path: &'static str,
            min_content: usize,
            marker: &'static str,
            marker_text: &'static str,
            min_marker: usize,
        }
        let sites = [
            SmokeSite {
                url: "https://example.com/",
                host: "example.com",
                title: "example domain",
                path: "/",
                min_content: 100,
                marker: "p[lang=\"en\"]",
                marker_text: "documentation examples",
                min_marker: 10,
            },
            SmokeSite {
                url: "https://en.wikipedia.org/wiki/Poetry",
                host: "wikipedia.org",
                title: "poetry",
                path: "/wiki/Poetry",
                min_content: 1000,
                marker: "#firstHeading",
                marker_text: "poetry",
                min_marker: 3,
            },
            SmokeSite {
                url: "https://search.brave.com/search?q=poetry",
                host: "search.brave.com",
                title: "poetry",
                path: "/search?q=poetry",
                min_content: 1000,
                marker: "#search-page .snippet",
                marker_text: "poetry",
                min_marker: 20,
            },
            SmokeSite {
                url: "https://github.com/",
                host: "github.com",
                title: "github",
                path: "/",
                min_content: 1000,
                marker: "main",
                marker_text: "github",
                min_marker: 20,
            },
            SmokeSite {
                url: "https://www.youtube.com/",
                host: "youtube.com",
                title: "youtube",
                path: "/",
                min_content: 500,
                marker: "ytd-browse",
                marker_text: "try searching",
                min_marker: 50,
            },
            SmokeSite {
                url: "+ai poetry",
                host: "search.brave.com",
                title: "poetry",
                path: "poetry_ai=1",
                min_content: 1000,
                marker: "#search-page .snippet",
                marker_text: "poetry",
                min_marker: 20,
            },
        ];
        let mut results = Vec::new();
        for site in sites {
            browser::new_tab(&app, &state);
            thread::sleep(Duration::from_millis(250));
            let started = Instant::now();
            let nav = browser::navigate(&app, &state, site.url);
            let mut final_url = String::new();
            let mut title = String::new();
            let mut loading = true;
            let deadline = Instant::now() + Duration::from_secs(40);
            while Instant::now() < deadline {
                thread::sleep(Duration::from_millis(160));
                if let Ok(browser) = state.browser.lock() {
                    if let Some(tab) = browser.active_tab() {
                        final_url = tab.url.clone();
                        title = tab.title.clone();
                        loading = tab.loading;
                        if final_url.contains(site.host) && !loading {
                            break;
                        }
                    }
                }
            }
            let lower_title = title.to_ascii_lowercase();
            let bad_title = [
                "can't be reached",
                "cannot be reached",
                "privacy error",
                "access denied",
                "attention required",
                "just a moment",
                "not available",
                "before you continue",
                "consent",
                "verify you are human",
                "unusual traffic",
            ]
            .iter()
            .any(|needle| lower_title.contains(needle));
            let mut content_len = 0usize;
            let mut content_elements = 0usize;
            let mut content_sample = String::new();
            let mut marker_found = false;
            let mut marker_body = String::new();
            if !loading && final_url.contains(site.host) {
                // SPA shells such as YouTube finish the load event before their
                // client-rendered body exists; give the page a short settle.
                thread::sleep(Duration::from_millis(1800));
                let tab_id = state.browser.lock().map(|b| b.active_id()).unwrap_or(0);
                if let Some(webview) = app.get_webview(&format!("page-{tab_id}")) {
                    let selector = serde_json::to_string(site.marker).unwrap_or_else(|_| "\"\"".into());
                    let script = format!(
                        "(function(){{var b=document.body;var t=b?(b.innerText||b.textContent||'').trim():'';var m=document.querySelector({selector});var mt=m?(m.innerText||m.textContent||'').trim():'';var ms=mt.slice(0,60).replace(/[\\r\\n|]+/g,' ');document.title='POETRY_SMOKE|'+t.length+'|'+document.querySelectorAll('*').length+'|'+encodeURIComponent(t.slice(0,60))+'|'+(m?1:0)+'|'+ms;}})()"
                    );
                    let _ = webview.eval(script);
                    let probe_deadline = Instant::now() + Duration::from_secs(4);
                    while Instant::now() < probe_deadline {
                        thread::sleep(Duration::from_millis(100));
                        let marker = state.browser.lock().ok().and_then(|b| {
                            b.active_tab()
                                .and_then(|t| t.title.strip_prefix("POETRY_SMOKE|").map(|s| s.to_string()))
                        });
                        if let Some(value) = marker {
                            let mut parts = value.splitn(5, '|');
                            content_len = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                            content_elements = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                            content_sample = parts.next().unwrap_or("").to_string();
                            marker_found = parts.next().unwrap_or("") == "1";
                            marker_body = parts.next().unwrap_or("").to_string();
                            break;
                        }
                    }
                }
            }
            let title_ok = lower_title.contains(site.title);
            let path_ok = final_url.contains(site.path);
            let content_ok = content_len >= site.min_content;
            let marker_text_ok = smoke_marker_ok(true, &marker_body, site.marker_text, 0);
            let marker_ok = smoke_marker_ok(
                marker_found,
                &marker_body,
                site.marker_text,
                site.min_marker,
            );
            let ok = nav.is_ok()
                && final_url.contains(site.host)
                && !loading
                && title_ok
                && path_ok
                && content_ok
                && marker_ok
                && !bad_title;
            let elapsed = started.elapsed().as_millis();
            log_line(
                &profile,
                &format!(
                    "smoke {} -> {} | {} | {}ms | {}",
                    site.url,
                    if ok { "ok" } else { "fail" },
                    title,
                    elapsed,
                    final_url
                ),
            );
            results.push(json!({
                "url": site.url,
                "final_url": final_url,
                "title": title,
                "title_ok": title_ok,
                "path_ok": path_ok,
                "content_len": content_len,
                "min_content": site.min_content,
                "content_elements": content_elements,
                "content_sample": content_sample,
                "content_ok": content_ok,
                "marker": site.marker,
                "marker_found": marker_found,
                "marker_body": marker_body,
                "marker_text_ok": marker_text_ok,
                "min_marker": site.min_marker,
                "marker_ok": marker_ok,
                "ok": ok,
                "elapsed_ms": elapsed,
                "error": nav.err()
            }));
        }
        let passed = results
            .iter()
            .filter(|r| r.get("ok").and_then(|v| v.as_bool()).unwrap_or(false))
            .count();
        let ok = passed == results.len();
        let report = json!({
            "ok": ok,
            "passed": passed,
            "total": results.len(),
            "sites": results,
            "proxy_port": state.proxy_port,
            "version": crate::model::VERSION
        });
        let _ = std::fs::write(
            profile.join("smoke.json"),
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into()),
        );
        log_line(&profile, &format!("smoke finished: {passed}/{} passed", results.len()));
        app.exit(if ok { 0 } else { 2 });
    });
}

fn smoke_marker_ok(found: bool, body: &str, expected: &str, min_chars: usize) -> bool {
    found
        && body.chars().count() >= min_chars
        && (expected.is_empty()
            || body.to_ascii_lowercase().contains(&expected.to_ascii_lowercase()))
}

fn start_selftest(app: AppHandle) {
    thread::spawn(move || {
        let state = match app.try_state::<AppState>() {
            Some(s) => s,
            None => {
                let _ = std::fs::write(
                    std::env::temp_dir().join("poetry-selftest-failed.txt"),
                    "state missing",
                );
                app.exit(1);
                return;
            }
        };
        let profile = state.profile.clone();
        let fixture = match tiny_http::Server::http(("127.0.0.1", 0)) {
            Ok(server) => {
                let port = server
                    .server_addr()
                    .to_ip()
                    .map(|a| a.port())
                    .unwrap_or(0);
                thread::spawn(move || {
                    for request in server.incoming_requests() {
                        let mut response = tiny_http::Response::from_string(FIXTURE_HTML);
                        if let Ok(h) =
                            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
                        {
                            response.add_header(h);
                        }
                        let _ = request.respond(response);
                    }
                });
                port
            }
            Err(e) => {
                let _ = std::fs::write(
                    profile.join("selftest.json"),
                    format!("{{\"ok\":false,\"error\":\"fixture server: {e}\"}}"),
                );
                app.exit(1);
                return;
            }
        };

        thread::sleep(Duration::from_millis(1200));
        let url = format!("http://127.0.0.1:{fixture}/fixture");
        if let Err(e) = browser::navigate(&app, &state, &url) {
            let _ = std::fs::write(
                profile.join("selftest.json"),
                serde_json::to_string_pretty(&json!({"ok": false, "error": e})).unwrap(),
            );
            app.exit(1);
            return;
        }

        let mut title = String::new();
        let mut tabs = 0;
        let mut webviews = 0;
        let mut ui_ready = false;
        let mut ui_events = 0;
        let mut ui_controls = 0;
        let mut ui_drag = 0;
        let mut has_login = false;
        for _ in 0..180 {
            thread::sleep(Duration::from_millis(100));
            if let Ok(browser) = state.browser.lock() {
                title = browser
                    .tabs
                    .iter()
                    .find(|t| t.url.contains("/fixture"))
                    .map(|t| t.title.clone())
                    .unwrap_or_default();
                tabs = browser.tabs.len();
                has_login = browser
                    .tabs
                    .iter()
                    .find(|t| t.url.contains("/fixture"))
                    .map(|t| t.has_login)
                    .unwrap_or(false);
            }
            webviews = app.webviews().len();
            ui_ready = state
                .ui_ready
                .load(std::sync::atomic::Ordering::SeqCst);
            ui_events = state
                .ui_events
                .load(std::sync::atomic::Ordering::SeqCst);
            ui_controls = state
                .ui_controls
                .load(std::sync::atomic::Ordering::SeqCst);
            ui_drag = state.ui_drag.load(std::sync::atomic::Ordering::SeqCst);
            if title.contains("Poetry Fixture") && tabs >= 2 && ui_ready && ui_events > 0 && has_login {
                break;
            }
            if !title.is_empty() && tabs >= 2 && webviews >= 3 {
                // The bridge shortcut created a tab; give the title a moment.
            }
        }

        let proxy_blocked = state
            .proxy_port
            .map(|port| check_proxy_blocks(port))
            .unwrap_or(false);
        let window = app.get_window("main");
        let decorated = window.as_ref().and_then(|w| w.is_decorated().ok());
        let resizable = window.as_ref().and_then(|w| w.is_resizable().ok());
        let ok = title.contains("Poetry Fixture")
            && tabs >= 2
            && proxy_blocked
            && ui_ready
            && ui_events > 0
            && ui_controls == 3
            && ui_drag >= 3
            && has_login
            && decorated == Some(false)
            && resizable == Some(true);
        let report = json!({
            "ok": ok,
            "title": title,
            "ui_ready": ui_ready,
            "ui_events": ui_events,
            "window_controls": ui_controls,
            "drag_regions": ui_drag,
            "fixture_login": has_login,
            "ui_tabs": state.ui_tabs.load(std::sync::atomic::Ordering::SeqCst),
            "tabs": tabs,
            "webviews": webviews,
            "window_decorated": decorated,
            "window_resizable": resizable,
            "proxy_port": state.proxy_port,
            "bridge_port": state.bridge_port,
            "proxy_blocked_doubleclick": proxy_blocked,
            "shields_blocked": state.shields.stats().blocked,
            "extensions": state.extensions.lock().map(|e| e.list.len()).unwrap_or(0),
            "filters": state.shields.lists().len(),
            "profile": profile.display().to_string(),
            "checked_at_ms": model::now_ms(),
        });
        let _ = std::fs::write(
            profile.join("selftest.json"),
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into()),
        );
        let _ = app.emit_to("chrome", "poetry-toast", json!({
            "text": if ok { "Poetry self-test passed." } else { "Poetry self-test found a problem: see selftest.json." },
            "kind": if ok { "success" } else { "error" }
        }));
        thread::sleep(Duration::from_millis(900));
        app.exit(if ok { 0 } else { 1 });
    });
}

fn check_proxy_blocks(port: u16) -> bool {
    use std::io::{Read, Write};
    let Ok(mut stream) = std::net::TcpStream::connect(("127.0.0.1", port)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let req = "GET http://ad.doubleclick.net/ HTTP/1.1\r\nHost: ad.doubleclick.net\r\nConnection: close\r\n\r\n";
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut head = String::new();
    let mut buf = [0u8; 1];
    for _ in 0..256 {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(_) => {
                head.push(buf[0] as char);
                if head.ends_with("\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    head.starts_with("HTTP/1.1 403")
}

const FIXTURE_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Poetry Fixture</title>
<style>
body{font:16px/1.5 system-ui;background:#140a1e;color:#f6eaff;padding:48px}h1{font:600 42px Georgia,serif;color:#e9c8ff}
.ad-slot{width:320px;height:90px;border:1px dashed #a855f7;display:grid;place-items:center}
</style></head>
<body><h1>Poetry Fixture</h1><p>This local page proves the page webview, title bridge and tabs.</p>
<div class="ad-slot">A polite test ad slot</div>
<form><label>Email <input type="email" autocomplete="username"></label><br><label>Password <input type="password"></label></form>
<script>
setTimeout(function(){document.dispatchEvent(new KeyboardEvent('keydown',{key:'t',ctrlKey:true,bubbles:true}));},1400);
</script></body></html>"#;

#[cfg(test)]
mod smoke_marker_tests {
    use super::smoke_marker_ok;

    #[test]
    fn missing_marker_fails() {
        assert!(!smoke_marker_ok(false, "main shell content", "github", 5));
    }

    #[test]
    fn short_marker_fails() {
        assert!(!smoke_marker_ok(true, "main", "", 50));
    }

    #[test]
    fn wrong_marker_text_fails() {
        assert!(!smoke_marker_ok(
            true,
            "A consent page",
            "poetry",
            5
        ));
    }

    #[test]
    fn valid_marker_passes() {
        assert!(smoke_marker_ok(
            true,
            "GitHub shell content",
            "github",
            5
        ));
        assert!(smoke_marker_ok(true, "Poetry", "poetry", 3));
    }
}

