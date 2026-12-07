use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl};
use url::Url;

use crate::model::{
    host_of, is_secure, log_line, parse_navigation, random_hex, SessionFile, SessionTab, Mode,
};
use crate::page::{self, PageConfig};
use crate::state::{command, window_logical_size, AppState, BrowserSnapshot, toast};

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub input: String,
    pub loading: bool,
    pub secure: bool,
    pub favicon: Option<String>,
    pub suspended: bool,
    pub has_login: bool,
    pub allow_ai: bool,
    pub zoom: f64,
    pub history: Vec<String>,
    pub history_index: usize,
    pub webview_ready: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TabView {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub input: String,
    pub loading: bool,
    pub secure: bool,
    pub favicon: Option<String>,
    pub suspended: bool,
    pub has_login: bool,
    pub allow_ai: bool,
    pub can_back: bool,
    pub can_forward: bool,
}

pub struct Browser {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub panel: Option<String>,
    pub next_id: u64,
    pub w: f64,
    pub h: f64,
    pub full: bool,
}

impl Browser {
    pub fn from_session(file: SessionFile) -> Self {
        let mut tabs: Vec<Tab> = Vec::new();
        for (idx, tab) in file.tabs.into_iter().enumerate() {
            let id = idx as u64 + 1;
            let url = if tab.url.starts_with("http://") || tab.url.starts_with("https://") {
                tab.url
            } else {
                String::new()
            };
            tabs.push(Tab {
                id,
                title: if tab.title.is_empty() { "New tab".into() } else { tab.title },
                input: url.clone(),
                secure: is_secure(&url),
                favicon: None,
                suspended: !url.is_empty(),
                has_login: false,
                allow_ai: false,
                zoom: 1.0,
                history: if url.is_empty() { Vec::new() } else { vec![url.clone()] },
                history_index: if url.is_empty() { 0 } else { 0 },
                webview_ready: false,
                loading: false,
                url,
            });
        }
        if tabs.is_empty() {
            tabs.push(blank_tab(1));
        }
        let next_id = tabs.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        let active = file.active.min(tabs.len().saturating_sub(1));
        let full = tabs.get(active).map(|t| t.url.is_empty()).unwrap_or(true);
        Self {
            tabs,
            active,
            panel: None,
            next_id,
            w: 1440.0,
            h: 900.0,
            full,
        }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    pub fn active_id(&self) -> u64 {
        self.active_tab().map(|t| t.id).unwrap_or(0)
    }

    pub fn newtab(&self) -> bool {
        self.panel.is_none() && self.active_tab().map(|t| t.url.is_empty()).unwrap_or(true)
    }

    pub fn snapshot(&self) -> BrowserSnapshot {
        BrowserSnapshot {
            tabs: self
                .tabs
                .iter()
                .map(|t| TabView {
                    id: t.id,
                    title: if t.title.is_empty() { title_from_url(&t.url) } else { t.title.clone() },
                    url: t.url.clone(),
                    input: t.input.clone(),
                    loading: t.loading,
                    secure: t.secure,
                    favicon: t.favicon.clone(),
                    suspended: t.suspended,
                    has_login: t.has_login,
                    allow_ai: t.allow_ai,
                    can_back: t.history_index > 0,
                    can_forward: t.history_index + 1 < t.history.len(),
                })
                .collect(),
            active: self.active,
            panel: self.panel.clone(),
            full: self.panel.is_some() || self.active_tab().map(|t| t.url.is_empty()).unwrap_or(true),
            newtab: self.newtab(),
            w: self.w,
            h: self.h,
        }
    }

    pub fn session(&self) -> SessionFile {
        SessionFile {
            tabs: self
                .tabs
                .iter()
                .map(|t| SessionTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                })
                .collect(),
            active: self.active,
        }
    }

    pub fn add_blank(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(blank_tab(id));
        self.active = self.tabs.len() - 1;
        self.panel = None;
        id
    }

    pub fn add_url(&mut self, url: &str, title: &str) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            title: if title.is_empty() { title_from_url(url) } else { title.into() },
            url: url.to_string(),
            input: url.to_string(),
            loading: true,
            secure: is_secure(url),
            favicon: None,
            suspended: false,
            has_login: false,
            allow_ai: false,
            zoom: 1.0,
            history: vec![url.to_string()],
            history_index: 0,
            webview_ready: false,
        });
        self.active = self.tabs.len() - 1;
        self.panel = None;
        id
    }
}

fn blank_tab(id: u64) -> Tab {
    Tab {
        id,
        title: "New tab".into(),
        url: String::new(),
        input: String::new(),
        loading: false,
        secure: false,
        favicon: None,
        suspended: false,
        has_login: false,
        allow_ai: false,
        zoom: 1.0,
        history: Vec::new(),
        history_index: 0,
        webview_ready: false,
    }
}

pub fn title_from_url(url: &str) -> String {
    if url.is_empty() {
        "New tab".into()
    } else {
        host_of(url)
    }
}

pub fn record_nav(tab: &mut Tab, url: &str) {
    if url.is_empty() {
        return;
    }
    if tab.history.get(tab.history_index).map(|u| u == url).unwrap_or(false) {
        return;
    }
    if tab.history_index + 1 < tab.history.len() {
        tab.history.truncate(tab.history_index + 1);
    }
    tab.history.push(url.to_string());
    if tab.history.len() > 120 {
        tab.history.remove(0);
    }
    tab.history_index = tab.history.len().saturating_sub(1);
}

fn page_label(id: u64) -> String {
    format!("page-{id}")
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x.max(0.0), y.max(0.0)).into(),
        size: LogicalSize::new(w.max(1.0), h.max(1.0)).into(),
    }
}

pub fn startup(app: &AppHandle, state: &AppState) {
    let (w, h) = window_logical_size(app);
    {
        let mut browser = state.browser.lock().unwrap();
        browser.w = w;
        browser.h = h;
    }
    let index = state.browser.lock().map(|b| b.active).unwrap_or(0);
    let url = state
        .browser
        .lock()
        .ok()
        .and_then(|b| b.active_tab().map(|t| t.url.clone()))
        .unwrap_or_default();
    if !url.is_empty() {
        state.shields.set_active_url(&url);
        if let Err(e) = ensure_page_blocking(app, state, index) {
            log_line(&state.profile, &format!("page startup failed: {e}"));
            toast(app, "Poetry could not restore the last page.");
        }
    }
    apply_layout(app, state, false);
    state.emit(app);
    state.save_session();
}

fn build_builder(
    app: &AppHandle,
    label: &str,
    url: &str,
    init: String,
    proxy: Option<u16>,
    data_dir: Option<PathBuf>,
) -> Result<WebviewBuilder<tauri::Wry>, String> {
    let parsed = Url::parse(url).map_err(|e| format!("bad page url: {e}"))?;
    let app_load = app.clone();
    let app_title = app.clone();
    let app_window = app.clone();
    let mut builder = WebviewBuilder::new(label.to_string(), WebviewUrl::External(parsed))
        .initialization_script(init)
        .on_page_load(move |webview, payload| {
            let label = webview.label().to_string();
            let app = app_load.clone();
            on_page_load(&app, &label, payload.event(), payload.url());
        })
        .on_document_title_changed(move |webview, title| {
            let label = webview.label().to_string();
            let app = app_title.clone();
            on_title(&app, &label, &title);
        })
        .on_navigation(|url| {
            matches!(url.scheme(), "http" | "https" | "about" | "data" | "blob")
        })
        .on_new_window(move |url, _features| {
            let app = app_window.clone();
            let url = url.to_string();
            if url.starts_with("http://") || url.starts_with("https://") {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(120));
                    open_url_new_tab(&app, &url);
                });
            }
            NewWindowResponse::Deny
        });
    if let Some(dir) = data_dir {
        let _ = std::fs::create_dir_all(&dir);
        builder = builder.data_directory(dir);
    }
    if let Some(port) = proxy {
        let proxy_url = format!("http://127.0.0.1:{port}")
            .parse()
            .map_err(|e| format!("bad proxy: {e}"))?;
        builder = builder.proxy_url(proxy_url);
    }
    Ok(builder)
}

/// Ask for the page webview of the tab at `index` to exist.
///
/// Building a child WebView2 while the chrome webview is still delivering the
/// IPC call that triggered the navigation deadlocks: `Window::add_child` wants
/// the event loop to create the webview, but the loop is blocked inside the
/// IPC callback, so the call never returns, the command never replies and the
/// page never appears. Commands call this from that IPC thread, so the build is
/// handed to a worker instead; the event loop can then create the webview after
/// the callback unwinds. The blocking variant below is for the two callers that
/// are safe to build inline: app startup (before the event loop runs) and popup
/// tabs (already on their own thread).
pub fn ensure_page(app: &AppHandle, state: &AppState, index: usize) {
    let id = match state.browser.lock() {
        Ok(browser) => match browser.tabs.get(index) {
            Some(tab) => tab.id,
            None => return,
        },
        Err(_) => return,
    };
    if app.get_webview(&page_label(id)).is_some() {
        mark_page_ready(state, id);
        return;
    }
    if !state.begin_page_job(id) {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("poetry-page-{id}"))
        .spawn(move || {
            // Clear the reservation even if the webview builder panics, so the
            // tab does not stay permanently unable to open a page.
            let _job = PageJobGuard { app: app.clone(), id };
            let Some(state) = app.try_state::<AppState>() else {
                return;
            };
            let index = state
                .browser
                .lock()
                .ok()
                .and_then(|b| b.tabs.iter().position(|t| t.id == id));
            let result = match index {
                Some(index) => ensure_page_blocking(&app, &state, index),
                None => Ok(()),
            };
            let Some(state) = app.try_state::<AppState>() else {
                return;
            };
            if let Err(e) = result {
                log_line(&state.profile, &format!("page {id} failed: {e}"));
                reset_failed_tab(&state, id);
                apply_layout(&app, &state, false);
                toast(&app, "Poetry could not open that page. Try again from the address bar.");
                state.emit(&app);
                state.save_session();
            } else {
                apply_layout(&app, &state, true);
                state.emit(&app);
            }
        });
    if spawned.is_err() {
        state.finish_page_job(id);
        log_line(&state.profile, "page worker could not start");
    }
}

struct PageJobGuard {
    app: AppHandle,
    id: u64,
}

impl Drop for PageJobGuard {
    fn drop(&mut self) {
        if let Some(state) = self.app.try_state::<AppState>() {
            state.finish_page_job(self.id);
        }
    }
}

/// A page build failed, so show the new tab page again instead of a blank
/// content area. The typed address stays in `input`, so Enter retries it.
fn reset_failed_tab(state: &AppState, id: u64) {
    if let Ok(mut browser) = state.browser.lock() {
        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
            tab.loading = false;
            tab.webview_ready = false;
            tab.suspended = false;
            tab.url.clear();
            tab.title = "New tab".into();
        }
    }
}

fn ensure_page_blocking(app: &AppHandle, state: &AppState, index: usize) -> Result<(), String> {
    let (id, url, title, zoom) = {
        let browser = state.browser.lock().map_err(|e| e.to_string())?;
        let tab = browser.tabs.get(index).ok_or("tab not found")?;
        (tab.id, tab.url.clone(), tab.title.clone(), tab.zoom)
    };
    if url.is_empty() {
        return Ok(());
    }
    let label = page_label(id);
    if app.get_webview(&label).is_some() {
        mark_page_ready(state, id);
        return Ok(());
    }
    log_line(&state.profile, &format!("ensure_page: creating {label}"));
    set_page_loading(state, id);

    let settings = state.settings_clone();
    let payloads = state
        .extensions
        .lock()
        .map(|e| e.payloads())
        .unwrap_or_default();
    let cosmetic = state.shields.cosmetic_css(&url);
    let token = random_hex(16);
    if let Ok(mut tokens) = state.bridge_tokens.lock() {
        tokens.insert(id, token.clone());
    }
    let config = PageConfig {
        tab_id: id,
        token,
        endpoint: format!("http://127.0.0.1:{}", state.bridge_port),
        mode: match settings.mode {
            Mode::Lightweight => "lightweight",
            Mode::Normal => "normal",
            Mode::Speed => "speed",
        }
        .into(),
        cosmetic,
        extensions: payloads,
        ai_hidden: settings.brave_ai_hidden,
        custom_css: settings.custom_css.clone(),
        version: crate::model::VERSION.into(),
        tab_title: title,
    };
    let init = page::init_script(&config);
    let proxy = state.proxy_port.filter(|_| settings.proxy_enabled);
    let data_dir = proxy.map(|_| state.profile.join("cache").join("pages"));
    let window = app.get_window("main").ok_or("main window missing")?;
    let (w, h) = window_logical_size(app);
    let chrome_h = settings.chrome_height();
    let page_h = (h - chrome_h).max(1.0);

    let builder = build_builder(app, &label, &url, init.clone(), proxy, data_dir.clone())?;
    let webview = match window.add_child(
        builder,
        LogicalPosition::new(0.0, chrome_h),
        LogicalSize::new(w.max(1.0), page_h),
    ) {
        Ok(wv) => {
            log_line(&state.profile, &format!("ensure_page: {label} created"));
            wv
        }
        Err(e) => {
            log_line(
                &state.profile,
                &format!("ensure_page: {label} add_child failed: {e}"),
            );
            let fallback = build_builder(app, &label, &url, init, None, None)?;
            let wv = window
                .add_child(
                    fallback,
                    LogicalPosition::new(0.0, chrome_h),
                    LogicalSize::new(w.max(1.0), page_h),
                )
                .map_err(|e2| {
                    if let Ok(mut tokens) = state.bridge_tokens.lock() {
                        tokens.remove(&id);
                    }
                    format!("page webview failed: {e}; fallback failed: {e2}")
                })?;
            log_line(
                &state.profile,
                &format!("proxy unavailable for page webview, cosmetic shields only: {e}"),
            );
            wv
        }
    };
    let _ = webview.set_zoom(zoom);
    let _ = webview.hide();
    let current = state
        .browser
        .lock()
        .ok()
        .and_then(|b| b.tabs.iter().find(|t| t.id == id).map(|t| t.url.clone()));
    let Some(current) = current else {
        // The tab was closed while this worker waited for the event loop.
        close_webview(app, state, id);
        return Ok(());
    };
    // A second navigation can arrive while the webview was being built; the
    // builder started on the old URL, so hand the newer one to the webview now.
    if !current.is_empty() && current != url {
        if let Ok(parsed) = Url::parse(&current) {
            let _ = webview.navigate(parsed);
        }
    }
    mark_page_ready(state, id);
    Ok(())
}

fn mark_page_ready(state: &AppState, id: u64) {
    if let Ok(mut browser) = state.browser.lock() {
        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
            tab.webview_ready = true;
            tab.suspended = false;
        }
    }
}

fn set_page_loading(state: &AppState, id: u64) {
    if let Ok(mut browser) = state.browser.lock() {
        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
            tab.loading = true;
        }
    }
}

fn close_webview(app: &AppHandle, state: &AppState, id: u64) {
    if let Some(wv) = app.get_webview(&page_label(id)) {
        let _ = wv.close();
    }
    if let Ok(mut tokens) = state.bridge_tokens.lock() {
        tokens.remove(&id);
    }
}

fn navigate_webview(app: &AppHandle, state: &AppState, index: usize) -> Result<(), String> {
    let (id, url) = {
        let browser = state.browser.lock().map_err(|e| e.to_string())?;
        let tab = browser.tabs.get(index).ok_or("tab not found")?;
        (tab.id, tab.url.clone())
    };
    if url.is_empty() {
        return Ok(());
    }
    if let Some(wv) = app.get_webview(&page_label(id)) {
        if let Ok(parsed) = Url::parse(&url) {
            wv.navigate(parsed).map_err(|e| e.to_string())?;
            if let Ok(mut browser) = state.browser.lock() {
                if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
                    tab.loading = true;
                    tab.suspended = false;
                }
            }
            return Ok(());
        }
    }
    ensure_page(app, state, index);
    Ok(())
}

pub fn navigate(app: &AppHandle, state: &AppState, input: &str) -> Result<(), String> {
    let settings = state.settings_clone();
    let parsed = parse_navigation(input, &settings.search_engine);
    if let Some(panel) = parsed.internal {
        return set_panel(app, state, Some(panel));
    }
    if parsed.url.is_empty() {
        return Ok(());
    }
    let index = {
        let mut browser = state.browser.lock().map_err(|e| e.to_string())?;
        let index = browser.active;
        let tab = browser.active_tab_mut().ok_or("no active tab")?;
        tab.url = parsed.url.clone();
        tab.input = parsed.input.clone();
        tab.title = if tab.title == "New tab" || tab.title.is_empty() {
            title_from_url(&parsed.url)
        } else {
            tab.title.clone()
        };
        tab.loading = true;
        tab.secure = is_secure(&parsed.url);
        tab.suspended = false;
        tab.allow_ai = parsed.allow_ai;
        tab.favicon = None;
        record_nav(tab, &parsed.url);
        browser.panel = None;
        index
    };
    state.shields.set_active_url(&parsed.url);
    let nav_result = navigate_webview(app, state, index);
    if let Err(e) = &nav_result {
        log_line(&state.profile, &format!("navigate failed for {index}: {e}"));
    }
    nav_result?;
    apply_layout(app, state, true);
    state.emit(app);
    state.save_session();
    Ok(())
}

pub fn new_tab(app: &AppHandle, state: &AppState) {
    {
        if let Ok(mut browser) = state.browser.lock() {
            browser.add_blank();
        }
    }
    state.shields.set_active_url("");
    apply_layout(app, state, false);
    state.emit(app);
    if let Some(chrome) = app.get_webview("chrome") {
        let _ = chrome.show();
        let _ = chrome.set_focus();
    }
    state.save_session();
}

pub fn open_url_new_tab(app: &AppHandle, url: &str) {
    let state = match app.try_state::<AppState>() {
        Some(s) => s,
        None => return,
    };
    let index = {
        let mut browser = match state.browser.lock() {
            Ok(b) => b,
            Err(_) => return,
        };
        browser.add_url(url, "");
        browser.active
    };
    state.shields.set_active_url(url);
    if let Err(e) = ensure_page_blocking(app, &state, index) {
        log_line(&state.profile, &format!("popup tab failed: {e}"));
        toast(app, "Poetry could not open that link in a tab.");
    }
    apply_layout(app, &state, true);
    state.emit(app);
    state.save_session();
}

pub fn close_tab(app: &AppHandle, state: &AppState, id: u64) -> Result<(), String> {
    let (removed_active, new_index, close) = {
        let mut browser = state.browser.lock().map_err(|e| e.to_string())?;
        let Some(pos) = browser.tabs.iter().position(|t| t.id == id) else {
            return Ok(());
        };
        let was_active = pos == browser.active;
        browser.tabs.remove(pos);
        if browser.tabs.is_empty() {
            let new_id = browser.next_id;
            browser.next_id += 1;
            browser.tabs.push(blank_tab(new_id));
        }
        if browser.active >= browser.tabs.len() {
            browser.active = browser.tabs.len() - 1;
        } else if was_active {
            browser.active = pos.min(browser.tabs.len() - 1);
        } else if pos < browser.active {
            browser.active -= 1;
        }
        (was_active, browser.active, id)
    };
    close_webview(app, state, close);
    if removed_active {
        let url = state
            .browser
            .lock()
            .ok()
            .and_then(|b| b.tabs.get(new_index).map(|t| t.url.clone()))
            .unwrap_or_default();
        state.shields.set_active_url(&url);
        if !url.is_empty() {
            let _ = ensure_page(app, state, new_index);
        }
    }
    apply_layout(app, state, removed_active);
    state.emit(app);
    state.save_session();
    Ok(())
}

pub fn switch_tab(app: &AppHandle, state: &AppState, id: u64) -> Result<(), String> {
    let (old_id, index) = {
        let mut browser = state.browser.lock().map_err(|e| e.to_string())?;
        let Some(index) = browser.tabs.iter().position(|t| t.id == id) else {
            return Ok(());
        };
        let old_id = browser.active_id();
        browser.active = index;
        browser.panel = None;
        (old_id, index)
    };
    let mode = state.settings_clone().mode;
    if mode == Mode::Lightweight && old_id != id && old_id != 0 {
        if app.get_webview(&page_label(old_id)).is_some() {
            close_webview(app, state, old_id);
            if let Ok(mut browser) = state.browser.lock() {
                if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == old_id) {
                    tab.suspended = true;
                    tab.webview_ready = false;
                }
            }
        }
    }
    let url = state
        .browser
        .lock()
        .ok()
        .and_then(|b| b.tabs.get(index).map(|t| t.url.clone()))
        .unwrap_or_default();
    state.shields.set_active_url(&url);
    if !url.is_empty() {
        ensure_page(app, state, index);
    }
    apply_layout(app, state, true);
    state.emit(app);
    state.save_session();
    Ok(())
}

pub fn set_panel(app: &AppHandle, state: &AppState, panel: Option<String>) -> Result<(), String> {
    {
        let mut browser = state.browser.lock().map_err(|e| e.to_string())?;
        browser.panel = match panel {
            Some(p) if browser.panel.as_deref() == Some(p.as_str()) => None,
            other => other,
        };
    }
    apply_layout(app, state, false);
    state.emit(app);
    Ok(())
}

pub fn close_panel(app: &AppHandle, state: &AppState) {
    if let Ok(mut browser) = state.browser.lock() {
        browser.panel = None;
    }
    let index = state.browser.lock().map(|b| b.active).unwrap_or(0);
    let url = state
        .browser
        .lock()
        .ok()
        .and_then(|b| b.tabs.get(index).map(|t| t.url.clone()))
        .unwrap_or_default();
    if !url.is_empty() {
        let _ = ensure_page(app, state, index);
    }
    apply_layout(app, state, !url.is_empty());
    state.emit(app);
}

pub fn back(app: &AppHandle, state: &AppState) -> Result<(), String> {
    go_history(app, state, -1)
}

pub fn forward(app: &AppHandle, state: &AppState) -> Result<(), String> {
    go_history(app, state, 1)
}

fn go_history(app: &AppHandle, state: &AppState, direction: isize) -> Result<(), String> {
    let index = state.browser.lock().map(|b| b.active).unwrap_or(0);
    let target = {
        let mut browser = state.browser.lock().map_err(|e| e.to_string())?;
        let tab = browser.active_tab_mut().ok_or("no active tab")?;
        let next = tab.history_index as isize + direction;
        if next < 0 || next as usize >= tab.history.len() {
            return Ok(());
        }
        tab.history_index = next as usize;
        let url = tab.history[tab.history_index].clone();
        tab.url = url.clone();
        tab.input = url.clone();
        tab.secure = is_secure(&url);
        tab.loading = true;
        tab.suspended = false;
        browser.panel = None;
        url
    };
    state.shields.set_active_url(&target);
    navigate_webview(app, state, index)?;
    apply_layout(app, state, true);
    state.emit(app);
    state.save_session();
    Ok(())
}

pub fn reload(app: &AppHandle, state: &AppState) {
    let index = state.browser.lock().map(|b| b.active).unwrap_or(0);
    let id = state
        .browser
        .lock()
        .ok()
        .and_then(|b| b.tabs.get(index).map(|t| t.id))
        .unwrap_or(0);
    if let Some(wv) = app.get_webview(&page_label(id)) {
        let _ = wv.eval("location.reload()");
    } else {
        let _ = ensure_page(app, state, index);
    }
    if let Ok(mut browser) = state.browser.lock() {
        if let Some(tab) = browser.active_tab_mut() {
            tab.loading = true;
        }
    }
    state.emit(app);
}

pub fn stop(app: &AppHandle, state: &AppState) {
    let id = state.browser.lock().map(|b| b.active_id()).unwrap_or(0);
    if let Some(wv) = app.get_webview(&page_label(id)) {
        let _ = wv.eval("window.stop()");
    }
    if let Ok(mut browser) = state.browser.lock() {
        if let Some(tab) = browser.active_tab_mut() {
            tab.loading = false;
        }
    }
    state.emit(app);
}

pub fn zoom(app: &AppHandle, state: &AppState, delta: f64) {
    let (id, next) = {
        let Ok(mut browser) = state.browser.lock() else { return };
        let Some(tab) = browser.active_tab_mut() else { return };
        tab.zoom = (tab.zoom + delta).clamp(0.5, 2.5);
        (tab.id, tab.zoom)
    };
    if let Some(wv) = app.get_webview(&page_label(id)) {
        let _ = wv.set_zoom(next);
    }
}

pub fn zoom_reset(app: &AppHandle, state: &AppState) {
    let id = {
        let Ok(mut browser) = state.browser.lock() else { return };
        let Some(tab) = browser.active_tab_mut() else { return };
        tab.zoom = 1.0;
        tab.id
    };
    if let Some(wv) = app.get_webview(&page_label(id)) {
        let _ = wv.set_zoom(1.0);
    }
}

pub fn push_page_policy(app: &AppHandle, state: &AppState) {
    let ai_hidden = state.settings_clone().brave_ai_hidden;
    let tabs = state
        .browser
        .lock()
        .map(|b| b.tabs.iter().map(|t| (t.id, t.url.clone())).collect::<Vec<_>>())
        .unwrap_or_default();
    for (id, url) in tabs {
        let Some(webview) = app.get_webview(&page_label(id)) else {
            continue;
        };
        let _ = webview.eval(format!(
            "window.poetrySetAI && window.poetrySetAI({ai_hidden})"
        ));
        let css = state.shields.cosmetic_css(&url);
        if let Ok(json) = serde_json::to_string(&css) {
            let _ = webview.eval(format!(
                "window.poetrySetCosmetic && window.poetrySetCosmetic({json})"
            ));
        }
    }
}

pub fn start_picker(app: &AppHandle, state: &AppState) {
    let id = state.browser.lock().map(|b| b.active_id()).unwrap_or(0);
    if let Some(wv) = app.get_webview(&page_label(id)) {
        let _ = wv.eval("window.poetryStartPicker && window.poetryStartPicker()");
        toast(app, "Click the element you want to hide. Escape cancels.");
    } else {
        toast(app, "Open a page first, then pick an element.");
    }
}

pub fn bookmark_current(app: &AppHandle, state: &AppState) {
    let (url, title) = state
        .browser
        .lock()
        .ok()
        .and_then(|b| b.active_tab().map(|t| (t.url.clone(), t.title.clone())))
        .unwrap_or_default();
    if url.is_empty() {
        toast(app, "Open a page first.");
        return;
    }
    let added = state
        .bookmarks
        .lock()
        .map(|mut b| b.toggle(&url, &title))
        .unwrap_or(false);
    state.save_bookmarks();
    toast(app, if added { "Bookmarked this page." } else { "Bookmark removed." });
    state.emit(app);
}

pub fn set_mode(app: &AppHandle, state: &AppState, mode: Mode) -> Result<(), String> {
    {
        let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.mode = mode;
        let _ = settings.save(&state.profile);
    }
    let ids = state
        .browser
        .lock()
        .map(|b| b.tabs.iter().map(|t| t.id).collect::<Vec<_>>())
        .unwrap_or_default();
    let active = state.browser.lock().map(|b| b.active_id()).unwrap_or(0);
    if mode == Mode::Lightweight {
        for id in ids {
            if id != active {
                close_webview(app, state, id);
                if let Ok(mut browser) = state.browser.lock() {
                    if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
                        tab.suspended = true;
                        tab.webview_ready = false;
                    }
                }
            }
        }
    }
    let mode_str = match mode {
        Mode::Lightweight => "lightweight",
        Mode::Normal => "normal",
        Mode::Speed => "speed",
    };
    for id in state.browser.lock().map(|b| b.tabs.iter().map(|t| t.id).collect::<Vec<_>>()).unwrap_or_default() {
        if let Some(wv) = app.get_webview(&page_label(id)) {
            let _ = wv.eval(format!("window.poetrySetMode && window.poetrySetMode('{mode_str}')"));
        }
    }
    apply_layout(app, state, false);
    state.emit(app);
    Ok(())
}

pub fn apply_layout(app: &AppHandle, state: &AppState, focus_page: bool) {
    let (w, h) = window_logical_size(app);
    let settings = state.settings_clone();
    let chrome_h = settings.chrome_height();
    let (full, active_id, ids) = {
        let mut browser = match state.browser.lock() {
            Ok(b) => b,
            Err(_) => return,
        };
        browser.w = w;
        browser.h = h;
        let full = browser.panel.is_some()
            || browser.active_tab().map(|t| t.url.is_empty()).unwrap_or(true);
        browser.full = full;
        (
            full,
            browser.active_id(),
            browser.tabs.iter().map(|t| t.id).collect::<Vec<_>>(),
        )
    };

    if let Some(chrome) = app.get_webview("chrome") {
        let chrome_height = if full { h } else { chrome_h };
        let _ = chrome.set_bounds(rect(0.0, 0.0, w, chrome_height));
        let _ = chrome.show();
        if full && focus_page {
            let _ = chrome.set_focus();
        }
    }

    for id in ids {
        let Some(wv) = app.get_webview(&page_label(id)) else {
            continue;
        };
        if full || id != active_id {
            let _ = wv.hide();
        } else {
            let _ = wv.set_bounds(rect(0.0, chrome_h, w, (h - chrome_h).max(1.0)));
            let _ = wv.show();
            if focus_page {
                let _ = wv.set_focus();
            }
        }
    }
    // Page webviews are added above Tauri's resize overlay, so the side and
    // bottom borders stop resizing until the overlay is raised again.
    #[cfg(windows)]
    raise_resize_border(app);
}

/// Tauri's frameless resize overlay posts `WM_NCLBUTTONDOWN` to the parent asynchronously.
/// If that message is delayed past the mouse-up, Windows starts no resize at all. Subclass
/// the overlay so the resize request is forwarded synchronously instead, mirroring the
/// capture release and direct send a native sizing loop performs.
#[cfg(windows)]
mod resize_overlay {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const HTLEFT: usize = 10;
    const HTBOTTOMRIGHT: usize = 17;
    const SUBCLASS_ID: usize = 0x5042;

    static INSTALLED: AtomicUsize = AtomicUsize::new(0);

    type SubclassProc = unsafe extern "system" fn(
        hwnd: *mut c_void,
        msg: u32,
        wparam: usize,
        lparam: isize,
        id: usize,
        data: usize,
    ) -> isize;

    #[link(name = "user32")]
    extern "system" {
        fn GetParent(hwnd: *mut c_void) -> *mut c_void;
        fn ReleaseCapture() -> i32;
        fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[link(name = "comctl32")]
    extern "system" {
        fn SetWindowSubclass(
            hwnd: *mut c_void,
            proc: Option<SubclassProc>,
            id: usize,
            data: usize,
        ) -> i32;
        fn DefSubclassProc(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    }

    unsafe extern "system" fn proc(
        hwnd: *mut c_void,
        msg: u32,
        wparam: usize,
        lparam: isize,
        _id: usize,
        _data: usize,
    ) -> isize {
        if msg == WM_NCLBUTTONDOWN && (HTLEFT..=HTBOTTOMRIGHT).contains(&wparam) {
            let parent = unsafe { GetParent(hwnd) };
            if !parent.is_null() {
                unsafe {
                    ReleaseCapture();
                    SendMessageW(parent, WM_NCLBUTTONDOWN, wparam, lparam);
                }
                return 0;
            }
        }
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    pub fn install(overlay: *mut c_void) {
        if INSTALLED.load(Ordering::Acquire) == overlay as usize {
            return;
        }
        let installed = unsafe { SetWindowSubclass(overlay, Some(proc), SUBCLASS_ID, 0) };
        if installed != 0 {
            INSTALLED.store(overlay as usize, Ordering::Release);
        }
    }
}

#[cfg(windows)]
fn raise_resize_border(app: &AppHandle) {
    use std::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn GetWindow(hwnd: *mut c_void, command: u32) -> *mut c_void;
        fn GetClassNameW(hwnd: *mut c_void, name: *mut u16, max: i32) -> i32;
        fn SetWindowPos(
            hwnd: *mut c_void,
            after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    const GW_CHILD: u32 = 5;
    const GW_HWNDNEXT: u32 = 2;
    const HWND_TOP: *mut c_void = std::ptr::null_mut();
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_NOOWNERZORDER: u32 = 0x0200;

    let Some(window) = app.get_window("main") else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let parent = hwnd.0 as *mut c_void;
    let mut child = unsafe { GetWindow(parent, GW_CHILD) };
    while !child.is_null() {
        let mut name = [0u16; 64];
        let len = unsafe { GetClassNameW(child, name.as_mut_ptr(), name.len() as i32) };
        if len > 0
            && String::from_utf16_lossy(&name[..len as usize]) == "TAURI_DRAG_RESIZE_BORDERS"
        {
            unsafe {
                SetWindowPos(
                    child,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
            resize_overlay::install(child);
            return;
        }
        child = unsafe { GetWindow(child, GW_HWNDNEXT) };
    }
}

fn on_page_load(app: &AppHandle, label: &str, event: PageLoadEvent, url: &Url) {
    let Some(id) = label.strip_prefix("page-").and_then(|s| s.parse::<u64>().ok()) else {
        return;
    };
    let state = match app.try_state::<AppState>() {
        Some(s) => s,
        None => return,
    };
    let url_str = url.to_string();
    let mut changed = false;
    let is_active = state
        .browser
        .lock()
        .map(|b| b.active_id() == id)
        .unwrap_or(false);
    {
        let Ok(mut browser) = state.browser.lock() else {
            return;
        };
        let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        if tab.url != url_str && !url_str.starts_with("about:") {
            tab.url = url_str.clone();
            tab.input = url_str.clone();
            tab.secure = is_secure(&url_str);
            record_nav(tab, &url_str);
            changed = true;
        }
        match event {
            PageLoadEvent::Started => {
                tab.loading = true;
                tab.suspended = false;
                tab.webview_ready = true;
            }
            PageLoadEvent::Finished => {
                tab.loading = false;
                changed = true;
            }
        }
        if !url_str.starts_with("about:") && is_active {
            state.shields.set_active_url(&url_str);
        }
    }
    if matches!(event, PageLoadEvent::Finished) {
        let title = state
            .browser
            .lock()
            .ok()
            .and_then(|b| b.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()))
            .unwrap_or_default();
        if let Ok(mut history) = state.history.lock() {
            history.add(&url_str, &title);
        }
        state.save_history();
    }
    if changed {
        state.emit(app);
        state.save_session();
    }
}

fn on_title(app: &AppHandle, label: &str, title: &str) {
    let Some(id) = label.strip_prefix("page-").and_then(|s| s.parse::<u64>().ok()) else {
        return;
    };
    let state = match app.try_state::<AppState>() {
        Some(s) => s,
        None => return,
    };
    {
        let Ok(mut browser) = state.browser.lock() else {
            return;
        };
        let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        if !title.trim().is_empty() {
            tab.title = title.trim().to_string();
        }
    }
    let active = state.browser.lock().map(|b| b.active_id()).unwrap_or(0);
    if active == id {
        if let Some(window) = app.get_window("main") {
            let _ = window.set_title(title);
        }
    }
    state.emit(app);
    state.save_session();
}

pub fn on_page_event(app: &AppHandle, tab_id: u64, kind: &str, payload: Value) -> Result<(), String> {
    let state = app.try_state::<AppState>().ok_or("not ready")?;
    match kind {
        "title" => {
            let title = field_string(&payload, "title").or_else(|| payload.as_str().map(|s| s.to_string()));
            if let Some(title) = title {
                if let Ok(mut browser) = state.browser.lock() {
                    if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if !title.trim().is_empty() {
                            tab.title = title.trim().to_string();
                        }
                    }
                }
                let active = state.browser.lock().map(|b| b.active_id()).unwrap_or(0);
                if active == tab_id {
                    if let Some(window) = app.get_window("main") {
                        let _ = window.set_title(&title);
                    }
                }
                state.emit(app);
                state.save_session();
            }
        }
        "url" => {
            // Never trust a page-reported origin for the address bar. The live
            // webview URL is the authority; a captured bridge token must not be
            // able to make a hostile page look like a different secure site.
            let url = app
                .get_webview(&page_label(tab_id))
                .and_then(|wv| wv.url().ok())
                .map(|u| u.to_string())
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                .unwrap_or_default();
            if url.starts_with("http://") || url.starts_with("https://") {
                let mut changed = false;
                let is_active = state
                    .browser
                    .lock()
                    .map(|b| b.active_id() == tab_id)
                    .unwrap_or(false);
                if let Ok(mut browser) = state.browser.lock() {
                    if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if tab.url != url {
                            tab.url = url.clone();
                            tab.input = url.clone();
                            tab.secure = is_secure(&url);
                            record_nav(tab, &url);
                            changed = true;
                        }
                    }
                }
                if is_active {
                    state.shields.set_active_url(&url);
                }
                if changed {
                    state.emit(app);
                    state.save_session();
                }
            }
        }
        "favicon" => {
            let icon = field_string(&payload, "url").unwrap_or_default();
            if !icon.is_empty() {
                if let Ok(mut browser) = state.browser.lock() {
                    if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.favicon = Some(icon);
                    }
                }
                state.emit(app);
            }
        }
        "login" => {
            let has = payload.get("has").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Ok(mut browser) = state.browser.lock() {
                if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.has_login = has;
                }
            }
            state.emit(app);
        }
        "shortcut" => {
            if state.browser.lock().map(|b| b.active_id() != tab_id).unwrap_or(true) {
                return Ok(());
            }
            let action = field_string(&payload, "action").unwrap_or_default();
            handle_shortcut(app, &state, &action)?;
        }
        "picker" => {
            if state.browser.lock().map(|b| b.active_id() != tab_id).unwrap_or(true) {
                return Ok(());
            }
            let selector = field_string(&payload, "selector").unwrap_or_default();
            let url = state
                .browser
                .lock()
                .ok()
                .and_then(|b| b.tabs.iter().find(|t| t.id == tab_id).map(|t| t.url.clone()))
                .unwrap_or_default();
            if !selector.is_empty() && !url.is_empty() {
                if let Err(e) = state.shields.add_cosmetic(&url, &selector) {
                    toast(app, &format!("Could not save that rule: {e}"));
                } else {
                    if let Some(wv) = app.get_webview(&page_label(tab_id)) {
                        let _ = wv.eval(format!("window.poetryHideSelector && window.poetryHideSelector({})", serde_json::to_string(&selector).unwrap_or_else(|_| "\"\"".into())));
                    }
                    toast(app, "Element hidden on this site.");
                }
            }
        }
        "popup" => {
            if state.browser.lock().map(|b| b.active_id() != tab_id).unwrap_or(true) {
                return Ok(());
            }
            let url = field_string(&payload, "url").unwrap_or_default();
            if url.starts_with("http://") || url.starts_with("https://") {
                let allowed = {
                    let mut times = state.popup_times.lock().unwrap_or_else(|e| e.into_inner());
                    let now = Instant::now();
                    times.retain(|t| now.duration_since(*t) < Duration::from_secs(10));
                    if times.len() >= 4 {
                        false
                    } else {
                        times.push(now);
                        true
                    }
                };
                if !allowed {
                    toast(app, "Too many popups from this page.");
                    return Ok(());
                }
                // This handler can run on the WebView2 IPC thread, where
                // building a webview would deadlock; open the tab off-thread.
                let app = app.clone();
                if let Err(e) = std::thread::Builder::new()
                    .name("poetry-popup".into())
                    .spawn(move || open_url_new_tab(&app, &url))
                {
                    log_line(&state.profile, &format!("popup worker could not start: {e}"));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn field_string(payload: &Value, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| payload.as_str().map(|s| s.to_string()))
}

fn handle_shortcut(app: &AppHandle, state: &AppState, action: &str) -> Result<(), String> {
    match action {
        "focus-omnibox" => {
            if let Some(chrome) = app.get_webview("chrome") {
                let _ = chrome.show();
                let _ = chrome.set_focus();
                let _ = chrome.eval("window.poetryFocusOmnibox && window.poetryFocusOmnibox()");
            }
            command(app, "focus-omnibox");
        }
        "new-tab" => new_tab(app, state),
        "close-tab" => {
            let id = state.browser.lock().map(|b| b.active_id()).unwrap_or(0);
            if id != 0 {
                close_tab(app, state, id)?;
            }
        }
        "reload" => reload(app, state),
        "stop" => stop(app, state),
        "back" => back(app, state)?,
        "forward" => forward(app, state)?,
        "bookmark" => bookmark_current(app, state),
        "history" => {
            set_panel(app, state, Some("history".into()))?;
            if let Some(chrome) = app.get_webview("chrome") {
                let _ = chrome.show();
                let _ = chrome.set_focus();
            }
        }
        "settings" => {
            set_panel(app, state, Some("settings".into()))?;
            if let Some(chrome) = app.get_webview("chrome") {
                let _ = chrome.show();
                let _ = chrome.set_focus();
            }
        }
        "toggle-bookmarks" => {
            let mut visible = false;
            if let Ok(mut settings) = state.settings.lock() {
                settings.bookmarks_bar = !settings.bookmarks_bar;
                visible = settings.bookmarks_bar;
                let _ = settings.save(&state.profile);
            }
            apply_layout(app, state, false);
            state.emit(app);
            toast(app, if visible { "Bookmarks bar shown." } else { "Bookmarks bar hidden." });
        }
        "pick" => start_picker(app, state),
        "zoom-in" => zoom(app, state, 0.1),
        "zoom-out" => zoom(app, state, -0.1),
        "zoom-reset" => {
            zoom_reset(app, state);
        }
        _ => {}
    }
    Ok(())
}
