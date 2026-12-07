use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{AppHandle, Emitter, Manager};

use crate::browser::Browser;
use crate::extensions::Extensions;
use crate::model::{now_ms, History, Bookmarks, Settings, VERSION};
use crate::shields::Shields;
use crate::vault::Vault;

pub struct AppState {
    pub profile: PathBuf,
    pub page_jobs: Mutex<std::collections::HashSet<u64>>,
    pub ui_token: String,
    pub bridge_port: u16,
    pub bridge_tokens: crate::bridge::TokenMap,
    pub proxy_port: Option<u16>,
    pub settings: Mutex<Settings>,
    pub browser: Mutex<Browser>,
    pub history: Mutex<History>,
    pub bookmarks: Mutex<Bookmarks>,
    pub vault: Mutex<Vault>,
    pub extensions: Mutex<Extensions>,
    pub shields: Arc<Shields>,
    pub ui_ready: AtomicBool,
    pub ui_tabs: AtomicU64,
    pub ui_events: AtomicU64,
    pub ui_controls: AtomicU64,
    pub ui_drag: AtomicU64,
    pub maximized: AtomicBool,
    pub popup_times: Mutex<Vec<Instant>>,
}

impl AppState {
    pub fn new(
        profile: PathBuf,
        ui_token: String,
        bridge_port: u16,
        bridge_tokens: crate::bridge::TokenMap,
        proxy_port: Option<u16>,
        settings: Settings,
        browser: Browser,
        history: History,
        bookmarks: Bookmarks,
        vault: Vault,
        extensions: Extensions,
        shields: Arc<Shields>,
    ) -> Self {
        Self {
            profile,
            page_jobs: Mutex::new(std::collections::HashSet::new()),
            ui_token,
            bridge_port,
            bridge_tokens,
            proxy_port,
            settings: Mutex::new(settings),
            browser: Mutex::new(browser),
            history: Mutex::new(history),
            bookmarks: Mutex::new(bookmarks),
            vault: Mutex::new(vault),
            extensions: Mutex::new(extensions),
            shields,
            ui_ready: AtomicBool::new(false),
            ui_tabs: AtomicU64::new(0),
            ui_events: AtomicU64::new(0),
            ui_controls: AtomicU64::new(0),
            ui_drag: AtomicU64::new(0),
            maximized: AtomicBool::new(false),
            popup_times: Mutex::new(Vec::new()),
        }
    }

    pub fn snapshot(&self) -> Value {
        let browser = self
            .browser
            .lock()
            .map(|b| b.snapshot())
            .unwrap_or_default();
        let settings = self.settings.lock().map(|s| s.clone()).unwrap_or_default();
        let vault = self
            .vault
            .lock()
            .map(|mut v| {
                v.auto_lock_if_needed();
                v.status()
            })
            .ok();
        let extensions = self
            .extensions
            .lock()
            .map(|e| e.views())
            .unwrap_or_default();
        let top_sites = self
            .history
            .lock()
            .map(|h| h.top_sites(8))
            .unwrap_or_default();
        let history_count = self.history.lock().map(|h| h.entries.len()).unwrap_or(0);
        let bookmarks = self
            .bookmarks
            .lock()
            .map(|b| b.entries.clone())
            .unwrap_or_default();
        let active_host = browser
            .tabs
            .get(browser.active)
            .map(|t| crate::model::host_of(&t.url))
            .unwrap_or_default();
        let site_blocked = self.shields.stats_for(&active_host);
        let shield_stats = self.shields.stats();
        json!({
            "version": VERSION,
            "profile": self.profile.display().to_string(),
            "tabs": browser.tabs,
            "active": browser.active,
            "panel": browser.panel,
            "full": browser.full,
            "newtab": browser.newtab,
            "window": { "w": browser.w, "h": browser.h, "chrome": settings.chrome_height() },
            "settings": settings,
            "mode": settings.mode,
            "shield": {
                "enabled": self.shields.is_enabled(),
                "allowed": self.shields.active_allowed(),
                "site": active_host,
                "site_blocked": site_blocked,
                "blocked": shield_stats.blocked,
                "requests": shield_stats.requests,
                "proxy": self.proxy_port,
                "lists": self.shields.lists(),
            },
            "vault": vault,
            "extensions": extensions,
            "top_sites": top_sites,
            "bookmarks": bookmarks,
            "history_count": history_count,
            "launch_ms": now_ms(),
        })
    }

    pub fn emit(&self, app: &AppHandle) {
        let snapshot = self.snapshot();
        let _ = app.emit_to("chrome", "poetry-state", snapshot);
    }

    pub fn save_session(&self) {
        let file = self
            .browser
            .lock()
            .map(|b| b.session())
            .unwrap_or_default();
        file.save(&self.profile);
    }

    pub fn save_history(&self) {
        if let Ok(h) = self.history.lock() {
            h.save(&self.profile);
        }
    }

    pub fn save_bookmarks(&self) {
        if let Ok(b) = self.bookmarks.lock() {
            b.save(&self.profile);
        }
    }

    pub fn save_settings(&self) {
        if let Ok(s) = self.settings.lock() {
            let _ = s.save(&self.profile);
        }
    }

    /// Reserve the right to build the page webview for `tab_id`.
    /// Returns false when another worker already owns the build, so two
    /// navigations in quick succession cannot race the same webview label.
    pub fn begin_page_job(&self, tab_id: u64) -> bool {
        let mut jobs = self.page_jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.insert(tab_id)
    }

    pub fn finish_page_job(&self, tab_id: u64) {
        let mut jobs = self.page_jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.remove(&tab_id);
    }

    pub fn page_token_ok(&self, tab_id: u64, token: &str) -> bool {
        self.bridge_tokens
            .lock()
            .map(|t| t.get(&tab_id).map(|v| v == token).unwrap_or(false))
            .unwrap_or(false)
    }

    pub fn settings_clone(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

}

impl Default for BrowserSnapshot {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            panel: None,
            full: true,
            newtab: true,
            w: 1440.0,
            h: 900.0,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BrowserSnapshot {
    pub tabs: Vec<crate::browser::TabView>,
    pub active: usize,
    pub panel: Option<String>,
    pub full: bool,
    pub newtab: bool,
    pub w: f64,
    pub h: f64,
}

pub fn window_logical_size(app: &AppHandle) -> (f64, f64) {
    if let Some(window) = app.get_window("main") {
        if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
            return (size.width as f64 / scale, size.height as f64 / scale);
        }
    }
    (1440.0, 900.0)
}

pub fn toast(app: &AppHandle, text: &str) {
    let _ = app.emit_to(
        "chrome",
        "poetry-toast",
        json!({ "text": text, "kind": "info" }),
    );
}

pub fn command(app: &AppHandle, name: &str) {
    let _ = app.emit_to("chrome", "poetry-command", json!({ "command": name }));
}

