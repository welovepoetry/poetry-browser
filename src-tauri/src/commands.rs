use arboard::Clipboard;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};

use crate::browser;
use crate::model::{host_of, log_line, Mode, Settings, Wallpaper};
use crate::state::{command, toast, AppState};

pub fn handle(app: &AppHandle, state: &AppState, cmd: &str, args: &Value) -> Result<Value, String> {
    match cmd {
        "bootstrap" => Ok(state.snapshot()),
        "ui_ready" => {
            state
                .ui_ready
                .store(true, std::sync::atomic::Ordering::SeqCst);
            state.ui_tabs.store(
                args.get("tabs").and_then(|v| v.as_u64()).unwrap_or(0),
                std::sync::atomic::Ordering::SeqCst,
            );
            state.ui_controls.store(
                args.get("controls").and_then(|v| v.as_u64()).unwrap_or(0),
                std::sync::atomic::Ordering::SeqCst,
            );
            state.ui_drag.store(
                args.get("drag").and_then(|v| v.as_u64()).unwrap_or(0),
                std::sync::atomic::Ordering::SeqCst,
            );
            log_line(&state.profile, "chrome UI ready");
            Ok(json!({"ok": true}))
        }
        "ui_event" => {
            state
                .ui_events
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(json!({"ok": true}))
        }
        "window_state" => {
            let window = main_window(app)?;
            let maximized = window.is_maximized().unwrap_or(false);
            state
                .maximized
                .store(maximized, std::sync::atomic::Ordering::SeqCst);
            Ok(json!({ "maximized": maximized }))
        }
        "window_minimize" => {
            main_window(app)?.minimize().map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "window_toggle_maximize" => {
            let window = main_window(app)?;
            if window.is_maximized().unwrap_or(false) {
                window.unmaximize().map_err(|e| e.to_string())?;
            } else {
                window.maximize().map_err(|e| e.to_string())?;
            }
            Ok(json!({"ok": true}))
        }
        "window_close" => {
            main_window(app)?.close().map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "navigate" => {
            let input = string_arg(args, "input");
            browser::navigate(app, state, &input)?;
            Ok(json!({"ok": true}))
        }
        "new_tab" => {
            browser::new_tab(app, state);
            Ok(json!({"ok": true}))
        }
        "close_tab" => {
            let id = u64_arg(args, "id");
            browser::close_tab(app, state, id)?;
            Ok(json!({"ok": true}))
        }
        "switch_tab" => {
            let id = u64_arg(args, "id");
            browser::switch_tab(app, state, id)?;
            Ok(json!({"ok": true}))
        }
        "reorder_tabs" => {
            reorder_tabs(app, state, args)?;
            Ok(json!({"ok": true}))
        }
        "back" => {
            browser::back(app, state)?;
            Ok(json!({"ok": true}))
        }
        "forward" => {
            browser::forward(app, state)?;
            Ok(json!({"ok": true}))
        }
        "reload" => {
            browser::reload(app, state);
            Ok(json!({"ok": true}))
        }
        "stop" => {
            browser::stop(app, state);
            Ok(json!({"ok": true}))
        }
        "set_panel" => {
            let panel = args.get("panel").and_then(|v| v.as_str()).map(|s| s.to_string());
            browser::set_panel(app, state, panel)?;
            Ok(json!({"ok": true}))
        }
        "close_panel" => {
            browser::close_panel(app, state);
            Ok(json!({"ok": true}))
        }
        "set_mode" => {
            let mode = parse_mode(&string_arg(args, "mode"))?;
            browser::set_mode(app, state, mode)?;
            Ok(json!({"ok": true}))
        }
        "set_setting" => set_setting(app, state, args),
        "history_list" => history_list(state, args),
        "history_clear" => {
            if let Ok(mut history) = state.history.lock() {
                history.entries.clear();
            }
            state.save_history();
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "history_remove" => {
            let url = string_arg(args, "url");
            if let Ok(mut history) = state.history.lock() {
                history.entries.retain(|e| e.url != url);
            }
            state.save_history();
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "bookmarks_list" => Ok(json!({
            "bookmarks": state.bookmarks.lock().map(|b| b.entries.clone()).unwrap_or_default()
        })),
        "bookmark_current" => {
            browser::bookmark_current(app, state);
            Ok(json!({"ok": true}))
        }
        "bookmark_remove" => {
            let url = string_arg(args, "url");
            if let Ok(mut bookmarks) = state.bookmarks.lock() {
                bookmarks.entries.retain(|b| b.url != url);
            }
            state.save_bookmarks();
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "bookmark_add" => {
            let url = string_arg(args, "url");
            let title = string_arg(args, "title");
            if !url.is_empty() {
                if let Ok(mut bookmarks) = state.bookmarks.lock() {
                    if !bookmarks.contains(&url) {
                        bookmarks.toggle(&url, &title);
                    }
                }
                state.save_bookmarks();
                state.emit(app);
            }
            Ok(json!({"ok": true}))
        }
        "toggle_bookmarks_bar" => {
            let value = {
                let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
                settings.bookmarks_bar = !settings.bookmarks_bar;
                let _ = settings.save(&state.profile);
                settings.bookmarks_bar
            };
            browser::apply_layout(app, state, false);
            state.emit(app);
            Ok(json!({"ok": true, "visible": value}))
        }
        "focus_omnibox" => {
            if let Some(chrome) = app.get_webview("chrome") {
                let _ = chrome.show();
                let _ = chrome.set_focus();
                let _ = chrome.eval("window.poetryFocusOmnibox && window.poetryFocusOmnibox()");
            }
            command(app, "focus-omnibox");
            Ok(json!({"ok": true}))
        }
        "zoom_in" => {
            browser::zoom(app, state, 0.1);
            Ok(json!({"ok": true}))
        }
        "zoom_out" => {
            browser::zoom(app, state, -0.1);
            Ok(json!({"ok": true}))
        }
        "zoom_reset" => {
            browser::zoom_reset(app, state);
            Ok(json!({"ok": true}))
        }
        "shields_stats" => Ok(json!({
            "stats": state.shields.stats(),
            "lists": state.shields.lists(),
            "allowlist": state.shields.allowlist(),
            "site": state.shields.active_host(),
            "site_blocked": state.shields.stats_for(&state.shields.active_host()),
            "enabled": state.shields.is_enabled(),
            "allowed": state.shields.active_allowed(),
        })),
        "shields_toggle" => {
            let enabled = bool_arg(args, "enabled");
            state.shields.set_enabled(enabled);
            if let Ok(mut settings) = state.settings.lock() {
                settings.shields_enabled = enabled;
                let _ = settings.save(&state.profile);
            }
            browser::push_page_policy(app, state);
            state.emit(app);
            Ok(json!({"ok": true, "enabled": enabled}))
        }
        "shields_site_toggle" => {
            let host = state.shields.active_host();
            if host.is_empty() {
                return Err("Open a site first.".into());
            }
            let allowed = bool_arg(args, "allowed");
            state.shields.allow_site(&host, allowed);
            persist_allowlist(state);
            browser::push_page_policy(app, state);
            state.emit(app);
            Ok(json!({"ok": true, "host": host, "allowed": allowed}))
        }
        "shields_allow_remove" => {
            let host = string_arg(args, "host");
            if host.is_empty() {
                return Err("host required".into());
            }
            state.shields.allow_site(&host, false);
            persist_allowlist(state);
            browser::push_page_policy(app, state);
            state.emit(app);
            Ok(json!({"ok": true, "host": host}))
        }
        "shields_pick" => {
            browser::start_picker(app, state);
            Ok(json!({"ok": true}))
        }
        "shields_add_rule" => {
            let rule = string_arg(args, "rule");
            let settings = state.settings_clone();
            let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
            state
                .shields
                .add_custom_rule(&rule, &settings, &ext_rules)
                .map_err(|e| e.to_string())?;
            browser::push_page_policy(app, state);
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "shields_import" => {
            let picked = rfd::FileDialog::new()
                .add_filter("Filter list", &["txt"])
                .set_title("Import a Poetry filter list")
                .pick_file();
            let Some(path) = picked else {
                return Ok(json!({"cancelled": true}));
            };
            let settings = state.settings_clone();
            let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
            let id = state
                .shields
                .import_filter(&path, &settings, &ext_rules)
                .map_err(|e| e.to_string())?;
            if let Ok(mut settings) = state.settings.lock() {
                settings.shield_lists.insert(id.clone(), true);
                let _ = settings.save(&state.profile);
            }
            browser::push_page_policy(app, state);
            state.emit(app);
            Ok(json!({"ok": true, "id": id}))
        }
        "shields_set_list" => {
            let id = string_arg(args, "id");
            let enabled = bool_arg(args, "enabled");
            let settings = {
                let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
                settings.shield_lists.insert(id.clone(), enabled);
                let _ = settings.save(&state.profile);
                settings.clone()
            };
            let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
            state
                .shields
                .set_list_enabled(&id, enabled, &settings, &ext_rules)
                .map_err(|e| e.to_string())?;
            browser::push_page_policy(app, state);
            state.emit(app);
            Ok(json!({"ok": true, "lists": state.shields.lists()}))
        }
        "shields_rebuild" => {
            let settings = state.settings_clone();
            let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
            state
                .shields
                .rebuild(&settings, &ext_rules)
                .map_err(|e| e.to_string())?;
            browser::push_page_policy(app, state);
            state.emit(app);
            Ok(json!({"ok": true, "lists": state.shields.lists()}))
        }
        "vault_status" => {
            let status = vault_status(state);
            Ok(json!({ "vault": status }))
        }
        "vault_create" => {
            let password = string_arg(args, "password");
            let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
            vault.create(&password).map_err(|e| e.to_string())?;
            drop(vault);
            state.emit(app);
            Ok(json!({"ok": true, "vault": vault_status(state)}))
        }
        "vault_unlock" => {
            let password = string_arg(args, "password");
            {
                let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
                if let Err(e) = vault.unlock(&password) {
                    std::thread::sleep(Duration::from_millis(220));
                    return Err(e.to_string());
                }
            }
            state.emit(app);
            Ok(json!({"ok": true, "vault": vault_status(state)}))
        }
        "vault_lock" => {
            if let Ok(mut vault) = state.vault.lock() {
                vault.lock();
            }
            state.emit(app);
            Ok(json!({"ok": true, "vault": vault_status(state)}))
        }
        "vault_list" => {
            let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
            vault.auto_lock_if_needed();
            let entries = vault.list().map_err(|e| e.to_string())?;
            drop(vault);
            Ok(json!({"entries": entries, "vault": vault_status(state)}))
        }
        "vault_add" => {
            let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
            let id = vault
                .add(
                    string_arg(args, "title"),
                    string_arg(args, "username"),
                    string_arg(args, "password"),
                    string_arg(args, "url"),
                    string_arg(args, "notes"),
                )
                .map_err(|e| e.to_string())?;
            drop(vault);
            state.emit(app);
            Ok(json!({"ok": true, "id": id}))
        }
        "vault_update" => {
            let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
            let password = args.get("password").and_then(|v| v.as_str()).map(|s| s.to_string());
            vault
                .update(
                    &string_arg(args, "id"),
                    string_arg(args, "title"),
                    string_arg(args, "username"),
                    password,
                    string_arg(args, "url"),
                    string_arg(args, "notes"),
                )
                .map_err(|e| e.to_string())?;
            drop(vault);
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "vault_delete" => {
            let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
            vault.delete(&string_arg(args, "id")).map_err(|e| e.to_string())?;
            drop(vault);
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "vault_reveal" => {
            let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
            let password = vault.reveal(&string_arg(args, "id")).map_err(|e| e.to_string())?;
            Ok(json!({"password": password}))
        }
        "vault_copy" => {
            let password = {
                let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
                vault.reveal(&string_arg(args, "id")).map_err(|e| e.to_string())?
            };
            let mut clipboard = Clipboard::new().map_err(|e| e.to_string())?;
            clipboard.set_text(password.clone()).map_err(|e| e.to_string())?;
            let clear = password.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(25));
                if let Ok(mut clipboard) = Clipboard::new() {
                    if clipboard.get_text().ok().as_deref() == Some(clear.as_str()) {
                        let _ = clipboard.set_text(String::new());
                    }
                }
            });
            toast(app, "Password copied. Poetry clears it from the clipboard after 25 seconds.");
            Ok(json!({"ok": true}))
        }
        "vault_generate" => {
            let len = args.get("len").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            let symbols = args.get("symbols").and_then(|v| v.as_bool()).unwrap_or(true);
            Ok(json!({"password": crate::vault::generate_password(len, symbols)}))
        }
        "vault_export" => {
            let Some(path) = rfd::FileDialog::new()
                .set_file_name("poetry-vault-backup.pvlt")
                .add_filter("Poetry vault", &["pvlt"])
                .save_file()
            else {
                return Ok(json!({"cancelled": true}));
            };
            let vault = state.vault.lock().map_err(|e| e.to_string())?;
            vault.export(&path).map_err(|e| e.to_string())?;
            toast(app, "Encrypted vault backup written.");
            Ok(json!({"ok": true, "path": path.display().to_string()}))
        }
        "extensions_list" => Ok(json!({
            "extensions": state.extensions.lock().map(|e| e.views()).unwrap_or_default()
        })),
        "extensions_toggle" => {
            let id = string_arg(args, "id");
            let enabled = bool_arg(args, "enabled");
            {
                let mut extensions = state.extensions.lock().map_err(|e| e.to_string())?;
                extensions.set_enabled(&id, enabled).map_err(|e| e.to_string())?;
            }
            let settings = state.settings_clone();
            let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
            let _ = state.shields.rebuild(&settings, &ext_rules);
            state.emit(app);
            toast(app, "Extension updated. Reload the page to apply content scripts.");
            Ok(json!({"ok": true}))
        }
        "extensions_install" => {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Choose an extension folder")
                .pick_folder()
            else {
                return Ok(json!({"cancelled": true}));
            };
            let id = {
                let mut extensions = state.extensions.lock().map_err(|e| e.to_string())?;
                extensions.install_from_dir(&path).map_err(|e| e.to_string())?
            };
            let settings = state.settings_clone();
            let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
            let _ = state.shields.rebuild(&settings, &ext_rules);
            state.emit(app);
            toast(app, "Extension installed.");
            Ok(json!({"ok": true, "id": id}))
        }
        "extensions_remove" => {
            let id = string_arg(args, "id");
            {
                let mut extensions = state.extensions.lock().map_err(|e| e.to_string())?;
                extensions.remove(&id).map_err(|e| e.to_string())?;
            }
            let settings = state.settings_clone();
            let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
            let _ = state.shields.rebuild(&settings, &ext_rules);
            state.emit(app);
            toast(app, "Extension removed.");
            Ok(json!({"ok": true}))
        }
        "extensions_reload" => {
            {
                let mut extensions = state.extensions.lock().map_err(|e| e.to_string())?;
                extensions.reload().map_err(|e| e.to_string())?;
            }
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "extensions_panel" => {
            let id = string_arg(args, "id");
            let extensions = state.extensions.lock().map_err(|e| e.to_string())?;
            let Some((name, html)) = extensions.panel(&id) else {
                return Err("This extension has no toolbar panel.".into());
            };
            Ok(json!({"name": name, "html": html}))
        }
        "choose_wallpaper" => choose_wallpaper(app, state),
        "clear_wallpaper" => {
            {
                let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
                settings.wallpaper = Wallpaper::default();
                let _ = settings.save(&state.profile);
            }
            state.emit(app);
            Ok(json!({"ok": true}))
        }
        "app_info" => Ok(json!({
            "version": crate::model::VERSION,
            "profile": state.profile.display().to_string(),
            "bridge": state.bridge_port,
            "proxy": state.proxy_port,
            "extensions": state.extensions.lock().map(|e| e.list.len()).unwrap_or(0),
            "filters": state.shields.lists().len(),
            "mode": state.settings_clone().mode,
        })),
        "open_profile" => {
            open_path(&state.profile);
            Ok(json!({"ok": true}))
        }
        "quit" => {
            state.save_session();
            app.exit(0);
            Ok(json!({"ok": true}))
        }
        _ => Err(format!("unknown command: {cmd}")),
    }
}

fn set_setting(app: &AppHandle, state: &AppState, args: &Value) -> Result<Value, String> {
    let key = string_arg(args, "key");
    let value = args.get("value").cloned().unwrap_or(Value::Null);
    let mut apply_layout = false;
    let mut mode_change: Option<Mode> = None;
    let mut shields_enabled: Option<bool> = None;
    let mut autolock: Option<u64> = None;
    let mut reset_all = false;
    let mut policy_changed = false;
    {
        let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
        match key.as_str() {
            "theme" => {
                let v = value.as_str().unwrap_or("ink");
                if !["ink", "paper", "contrast"].contains(&v) {
                    return Err("unknown theme".into());
                }
                settings.theme = v.into();
            }
            "combo" => settings.combo = value.as_str().unwrap_or("royal-violet").into(),
            "accent" => {
                let v = value.as_str().unwrap_or("#540569");
                if !(v.starts_with('#') && (v.len() == 4 || v.len() == 7)) {
                    return Err("accent must be a hex colour".into());
                }
                settings.accent = v.into();
            }
            "custom_colors" => {
                settings.custom_colors = if value.is_null() {
                    None
                } else {
                    Some(serde_json::from_value(value.clone()).map_err(|e| e.to_string())?)
                };
            }
            "density" => {
                let v = value.as_str().unwrap_or("cozy");
                if !["compact", "cozy", "roomy"].contains(&v) {
                    return Err("unknown density".into());
                }
                settings.density = v.into();
            }
            "radius" => settings.radius = value.as_f64().unwrap_or(16.0).clamp(0.0, 32.0),
            "font_scale" => settings.font_scale = value.as_f64().unwrap_or(1.0).clamp(0.8, 1.45),
            "tab_style" => settings.tab_style = value.as_str().unwrap_or("soft").into(),
            "bookmarks_bar" => {
                settings.bookmarks_bar = value.as_bool().unwrap_or(false);
                apply_layout = true;
            }
            "motion" => settings.motion = value.as_bool().unwrap_or(true),
            "wallpaper" => {
                settings.wallpaper = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            }
            "newtab" => {
                settings.newtab = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            }
            "search_engine" => {
                let v = value.as_str().unwrap_or("").to_string();
                if !v.contains("%s") {
                    return Err("search URL must contain %s".into());
                }
                settings.search_engine = v;
            }
            "brave_ai_hidden" => {
                settings.brave_ai_hidden = value.as_bool().unwrap_or(true);
                policy_changed = true;
            }
            "mode" => {
                mode_change = Some(parse_mode(value.as_str().unwrap_or("normal"))?);
            }
            "shields_enabled" => {
                let enabled = value.as_bool().unwrap_or(true);
                settings.shields_enabled = enabled;
                shields_enabled = Some(enabled);
                policy_changed = true;
            }
            "suppress_shields" => {
                let enabled = value.as_bool().unwrap_or(true);
                settings.shields_enabled = enabled;
                shields_enabled = Some(enabled);
                policy_changed = true;
            }
            "autolock_minutes" => {
                let minutes = value.as_u64().unwrap_or(5).min(120);
                settings.autolock_minutes = minutes;
                autolock = Some(minutes);
            }
            "custom_css" => settings.custom_css = value.as_str().unwrap_or("").chars().take(60_000).collect(),
            "proxy_enabled" => settings.proxy_enabled = value.as_bool().unwrap_or(true),
            "shield_lists" => {
                settings.shield_lists = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            }
            "reset" => {
                *settings = Settings::default();
                reset_all = true;
            }
            _ => return Err(format!("unknown setting: {key}")),
        }
        let _ = settings.save(&state.profile);
    }
    if let Some(mode) = mode_change {
        browser::set_mode(app, state, mode)?;
    }
    if let Some(enabled) = shields_enabled {
        state.shields.set_enabled(enabled);
    }
    if let Some(minutes) = autolock {
        if let Ok(mut vault) = state.vault.lock() {
            vault.set_autolock(minutes);
        }
    }
    if apply_layout {
        browser::apply_layout(app, state, false);
    }
    if reset_all {
        state.shields.clear_allowlist();
        state.shields.set_enabled(true);
        browser::set_mode(app, state, Mode::Normal)?;
        if let Ok(mut vault) = state.vault.lock() {
            vault.set_autolock(5);
        }
        browser::apply_layout(app, state, false);
        let settings = state.settings_clone();
        let ext_rules = state.extensions.lock().map(|e| e.rules()).unwrap_or_default();
        let _ = state.shields.rebuild(&settings, &ext_rules);
    }
    if policy_changed || reset_all {
        browser::push_page_policy(app, state);
    }
    state.emit(app);
    Ok(json!({"ok": true, "settings": state.settings_clone()}))
}

fn history_list(state: &AppState, args: &Value) -> Result<Value, String> {
    let query = string_arg(args, "query").to_lowercase();
    let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(500) as usize;
    let entries: Vec<_> = state
        .history
        .lock()
        .map_err(|e| e.to_string())?
        .entries
        .iter()
        .filter(|e| {
            query.is_empty()
                || e.url.to_lowercase().contains(&query)
                || e.title.to_lowercase().contains(&query)
        })
        .take(limit)
        .cloned()
        .collect();
    Ok(json!({"entries": entries}))
}

fn reorder_tabs(app: &AppHandle, state: &AppState, args: &Value) -> Result<(), String> {
    let ids: Vec<u64> = args
        .get("ids")
        .and_then(|v| v.as_array())
        .map(|rows| rows.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default();
    if ids.is_empty() {
        return Ok(());
    }
    let mut browser = state.browser.lock().map_err(|e| e.to_string())?;
    let active_id = browser.active_id();
    let mut ordered = Vec::with_capacity(browser.tabs.len());
    for id in ids {
        if let Some(pos) = browser.tabs.iter().position(|t| t.id == id) {
            ordered.push(browser.tabs.remove(pos));
        }
    }
    ordered.append(&mut browser.tabs);
    browser.tabs = ordered;
    browser.active = browser.tabs.iter().position(|t| t.id == active_id).unwrap_or(0);
    drop(browser);
    state.emit(app);
    state.save_session();
    Ok(())
}

fn choose_wallpaper(app: &AppHandle, state: &AppState) -> Result<Value, String> {
    let picked = rfd::FileDialog::new()
        .set_title("Choose a video or image wallpaper")
        .add_filter("Video", &["mp4", "webm", "mov", "m4v"])
        .add_filter("Image", &["png", "jpg", "jpeg", "webp", "gif"])
        .pick_file();
    let Some(source) = picked else {
        return Ok(json!({"cancelled": true}));
    };
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let is_video = ["mp4", "webm", "mov", "m4v"].contains(&ext.as_str());
    let is_image = ["png", "jpg", "jpeg", "webp", "gif"].contains(&ext.as_str());
    if !is_video && !is_image {
        return Err("Choose an mp4, webm, png, jpg, webp or gif file.".into());
    }
    if std::fs::metadata(&source).map(|m| m.len()).unwrap_or(0) > 220_000_000 {
        return Err("That wallpaper is larger than 220 MB.".into());
    }
    let dir = state.profile.join("wallpapers");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("wallpaper-{}.{}", crate::model::random_hex(6), ext);
    let dest = dir.join(name);
    std::fs::copy(&source, &dest).map_err(|e| e.to_string())?;
    let path = dest.display().to_string();
    {
        let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.wallpaper = Wallpaper {
            kind: if is_video { "video".into() } else { "image".into() },
            path: Some(path.clone()),
            fit: "cover".into(),
            dim: 0.22,
            blur: 0.0,
            paused: false,
        };
        let _ = settings.save(&state.profile);
    }
    state.emit(app);
    Ok(json!({"ok": true, "path": path, "kind": if is_video { "video" } else { "image" }}))
}

fn vault_status(state: &AppState) -> crate::vault::VaultStatus {
    state
        .vault
        .lock()
        .map(|mut v| {
            v.auto_lock_if_needed();
            v.status()
        })
        .unwrap_or(crate::vault::VaultStatus {
            exists: false,
            unlocked: false,
            count: 0,
            autolock_minutes: 5,
            last_activity_ms: 0,
        })
}

fn persist_allowlist(state: &AppState) {
    if let Ok(mut settings) = state.settings.lock() {
        settings.shields_allowlist = state.shields.allowlist();
        let _ = settings.save(&state.profile);
    }
}

fn main_window(app: &AppHandle) -> Result<tauri::Window, String> {
    app.get_window("main")
        .ok_or_else(|| "main window missing".to_string())
}

fn parse_mode(value: &str) -> Result<Mode, String> {
    match value {
        "lightweight" => Ok(Mode::Lightweight),
        "normal" => Ok(Mode::Normal),
        "speed" => Ok(Mode::Speed),
        _ => Err("unknown mode".into()),
    }
}

fn string_arg(args: &Value, key: &str) -> String {
    args.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn bool_arg(args: &Value, key: &str) -> bool {
    args.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

fn u64_arg(args: &Value, key: &str) -> u64 {
    args.get(key).and_then(|v| v.as_u64()).unwrap_or(0)
}

fn open_path(path: &PathBuf) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[allow(dead_code)]
fn log(app: &AppHandle, message: &str) {
    if let Some(state) = app.try_state::<AppState>() {
        log_line(&state.profile, message);
    }
}

#[allow(dead_code)]
fn host(url: &str) -> String {
    host_of(url)
}
