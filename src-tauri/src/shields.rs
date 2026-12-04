use adblock::lists::ParseOptions;
use adblock::request::Request;
use adblock::{Engine, FilterSet};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::model::{host_of, log_line, Settings};

const EASYLIST: &str = include_str!("../assets/filters/easylist.txt");
const EASYPRIVACY: &str = include_str!("../assets/filters/easyprivacy.txt");
const POETRY_BASE: &str = include_str!("../assets/filters/poetry-base.txt");

const GENERIC_COSMETIC: &[&str] = &[
    "iframe[src*='doubleclick.net']",
    "iframe[src*='googlesyndication.com']",
    "iframe[src*='googleadservices.com']",
    "div[id^='google_ads_']",
    "div[id^='div-gpt-ad']",
    "ins.adsbygoogle",
    "[data-ad-slot]",
    "[data-ad-client]",
    "[aria-label='Advertisement']",
];

#[derive(Debug, Clone, Serialize)]
pub struct FilterListInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub builtin: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ShieldStats {
    pub blocked: u64,
    pub requests: u64,
    pub bytes: u64,
    pub by_site: HashMap<String, u64>,
    pub by_host: HashMap<String, u64>,
}

pub struct Shields {
    engine_tx: Mutex<Sender<EngineRequest>>,
    profile: PathBuf,
    enabled: AtomicBool,
    allowlist: Mutex<HashSet<String>>,
    user_cosmetic: Mutex<HashMap<String, Vec<String>>>,
    custom_rules: Mutex<String>,
    active_url: Mutex<String>,
    stats: Mutex<ShieldStats>,
    proxy_port: Mutex<Option<u16>>,
    list_state: Mutex<HashMap<String, bool>>,
    custom_lists: Mutex<Vec<FilterListInfo>>,
}

enum EngineRequest {
    Block {
        url: String,
        source: String,
        request_type: String,
        method: String,
        reply: SyncSender<bool>,
    },
    Cosmetic {
        url: String,
        reply: SyncSender<String>,
    },
    Generic {
        url: String,
        classes: Vec<String>,
        ids: Vec<String>,
        reply: SyncSender<String>,
    },
    Rebuild {
        list_state: HashMap<String, bool>,
        custom_lists: Vec<FilterListInfo>,
        extension_rules: Vec<String>,
        user_rules: String,
        reply: SyncSender<Result<(), String>>,
    },
}

impl Shields {
    pub fn new(profile: &Path, settings: &Settings, extension_rules: &[String]) -> Arc<Self> {
        let user_cosmetic = load_cosmetic(profile);
        let custom_rules = std::fs::read_to_string(profile.join("filters/user.txt")).unwrap_or_default();
        let list_state = settings.shield_lists.clone();
        let custom_lists = scan_custom_lists(profile, &list_state);
        let (tx, ready) = spawn_engine(
            profile.to_path_buf(),
            list_state.clone(),
            custom_lists.clone(),
            extension_rules.to_vec(),
            custom_rules.clone(),
            None,
        );
        if let Ok(Err(e)) = ready.recv_timeout(Duration::from_secs(120)) {
            log_line(profile, &format!("adblock build failed: {e}"));
        }
        Arc::new(Self {
            engine_tx: Mutex::new(tx),
            profile: profile.to_path_buf(),
            enabled: AtomicBool::new(settings.shields_enabled),
            allowlist: Mutex::new(settings.shields_allowlist.iter().cloned().collect()),
            user_cosmetic: Mutex::new(user_cosmetic),
            custom_rules: Mutex::new(custom_rules),
            active_url: Mutex::new(String::new()),
            stats: Mutex::new(ShieldStats::default()),
            proxy_port: Mutex::new(None),
            list_state: Mutex::new(list_state),
            custom_lists: Mutex::new(custom_lists),
        })
    }

    #[cfg(test)]
    pub fn new_test(rules: &str) -> Arc<Self> {
        let dir = std::env::temp_dir().join(format!("poetry-shields-test-{}", crate::model::random_hex(6)));
        let _ = std::fs::create_dir_all(&dir);
        let (tx, ready) = spawn_engine(
            dir.clone(),
            HashMap::new(),
            Vec::new(),
            Vec::new(),
            String::new(),
            Some(rules.to_string()),
        );
        let _ = ready.recv_timeout(Duration::from_secs(30));
        Arc::new(Self {
            engine_tx: Mutex::new(tx),
            profile: dir,
            enabled: AtomicBool::new(true),
            allowlist: Mutex::new(HashSet::new()),
            user_cosmetic: Mutex::new(HashMap::new()),
            custom_rules: Mutex::new(String::new()),
            active_url: Mutex::new(String::new()),
            stats: Mutex::new(ShieldStats::default()),
            proxy_port: Mutex::new(None),
            list_state: Mutex::new(HashMap::new()),
            custom_lists: Mutex::new(Vec::new()),
        })
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    pub fn set_active_url(&self, url: &str) {
        if let Ok(mut active) = self.active_url.lock() {
            *active = url.to_string();
        }
    }

    pub fn active_host(&self) -> String {
        self.active_url
            .lock()
            .map(|u| host_of(&u))
            .unwrap_or_default()
    }

    pub fn allow_site(&self, host: &str, allowed: bool) {
        if let Ok(mut list) = self.allowlist.lock() {
            if allowed {
                list.insert(host.to_string());
            } else {
                list.remove(host);
            }
        }
    }

    pub fn clear_allowlist(&self) {
        if let Ok(mut list) = self.allowlist.lock() {
            list.clear();
        }
    }

    pub fn site_allowed(&self, host: &str) -> bool {
        self.allowlist
            .lock()
            .map(|l| l.contains(host))
            .unwrap_or(false)
    }

    pub fn active_allowed(&self) -> bool {
        let host = self.active_host();
        !host.is_empty() && self.site_allowed(&host)
    }

    pub fn should_enable_for(&self, url: &str) -> bool {
        self.is_enabled() && !self.site_allowed(&host_of(url))
    }

    pub fn should_block(&self, url: &str, source_url: &str, request_type: &str, method: &str) -> bool {
        if !self.is_enabled() {
            return false;
        }
        let source_host = host_of(source_url);
        if !source_host.is_empty() && self.site_allowed(&source_host) {
            return false;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let sent = self.engine_tx.lock().map(|sender| {
            sender.send(EngineRequest::Block {
                url: url.to_string(),
                source: source_url.to_string(),
                request_type: request_type.to_string(),
                method: method.to_string(),
                reply: tx,
            })
        });
        if sent.is_err() || sent.ok().and_then(|r| r.ok()).is_none() {
            return false;
        }
        let blocked = rx.recv_timeout(Duration::from_secs(8)).unwrap_or(false);
        if blocked {
            self.record_block(url);
        }
        blocked
    }

    fn record_block(&self, url: &str) {
        if let Ok(mut stats) = self.stats.lock() {
            stats.requests += 1;
            stats.blocked += 1;
            let site = host_of(&self.active_url.lock().map(|u| u.clone()).unwrap_or_default());
            if !site.is_empty() {
                *stats.by_site.entry(site).or_insert(0) += 1;
            }
            let host = host_of(url);
            if !host.is_empty() {
                *stats.by_host.entry(host).or_insert(0) += 1;
            }
        }
    }

    pub fn record_request(&self, bytes: u64) {
        if let Ok(mut stats) = self.stats.lock() {
            stats.requests += 1;
            stats.bytes += bytes;
        }
    }

    pub fn stats(&self) -> ShieldStats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn stats_for(&self, host: &str) -> u64 {
        self.stats
            .lock()
            .map(|s| s.by_site.get(host).copied().unwrap_or(0))
            .unwrap_or(0)
    }

    pub fn cosmetic_css(&self, url: &str) -> String {
        if !self.should_enable_for(url) {
            return String::new();
        }
        let (tx, rx) = mpsc::sync_channel(1);
        if self
            .engine_tx
            .lock()
            .map(|s| s.send(EngineRequest::Cosmetic { url: url.to_string(), reply: tx }).is_ok())
            .unwrap_or(false)
        {
            let mut css = rx.recv_timeout(Duration::from_secs(8)).unwrap_or_default();
            css.push('\n');
            css.push_str(&self.picker_css(url));
            css
        } else {
            String::new()
        }
    }

    fn picker_css(&self, url: &str) -> String {
        let host = host_of(url);
        let mut selectors = Vec::new();
        if let Ok(user) = self.user_cosmetic.lock() {
            if let Some(rules) = user.get(&host) {
                selectors.extend(rules.iter().cloned());
            }
        }
        selectors.sort();
        selectors.dedup();
        let body = selectors
            .iter()
            .map(|s| format!("{s}{{display:none !important;}}"))
            .collect::<Vec<_>>()
            .join("\n");
        body
    }

    pub fn generic_css(&self, url: &str, classes: &[String], ids: &[String]) -> String {
        if !self.should_enable_for(url) {
            return String::new();
        }
        let (tx, rx) = mpsc::sync_channel(1);
        if self
            .engine_tx
            .lock()
            .map(|s| {
                s.send(EngineRequest::Generic {
                    url: url.to_string(),
                    classes: classes.to_vec(),
                    ids: ids.to_vec(),
                    reply: tx,
                })
                .is_ok()
            })
            .unwrap_or(false)
        {
            rx.recv_timeout(Duration::from_secs(8)).unwrap_or_default()
        } else {
            String::new()
        }
    }

    pub fn lists(&self) -> Vec<FilterListInfo> {
        let state = self.list_state.lock().map(|s| s.clone()).unwrap_or_default();
        let mut out = vec![
            FilterListInfo {
                id: "easylist".into(),
                name: "EasyList".into(),
                description: "The community-maintained base ad filter list.".into(),
                enabled: state.get("easylist").copied().unwrap_or(true),
                builtin: true,
            },
            FilterListInfo {
                id: "easyprivacy".into(),
                name: "EasyPrivacy".into(),
                description: "Tracking pixels, analytics and privacy-invasive scripts.".into(),
                enabled: state.get("easyprivacy").copied().unwrap_or(true),
                builtin: true,
            },
            FilterListInfo {
                id: "poetry-base".into(),
                name: "Poetry Base".into(),
                description: "Extra ad, popup and annoyance rules curated for Poetry.".into(),
                enabled: state.get("poetry-base").copied().unwrap_or(true),
                builtin: true,
            },
        ];
        if let Ok(custom) = self.custom_lists.lock() {
            for mut info in custom.iter().cloned() {
                info.enabled = state.get(&info.id).copied().unwrap_or(true);
                out.push(info);
            }
        }
        out
    }

    pub fn rebuild(&self, settings: &Settings, extension_rules: &[String]) -> anyhow::Result<()> {
        // Settings is the source of truth. Reset-all and list edits change it,
        // and the engine must not keep the previous list state alive.
        let state = settings.shield_lists.clone();
        if let Ok(mut current) = self.list_state.lock() {
            *current = state.clone();
        }
        let custom = self.custom_lists.lock().map(|c| c.clone()).unwrap_or_default();
        let rules = self.custom_rules.lock().map(|r| r.clone()).unwrap_or_default();
        let (tx, rx) = mpsc::sync_channel(1);
        self.engine_tx
            .lock()
            .map_err(|e| anyhow::anyhow!(e.to_string()))?
            .send(EngineRequest::Rebuild {
                list_state: state,
                custom_lists: custom,
                extension_rules: extension_rules.to_vec(),
                user_rules: rules,
                reply: tx,
            })
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        match rx.recv_timeout(Duration::from_secs(120)) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(anyhow::anyhow!(e)),
            Err(e) => Err(anyhow::anyhow!(e.to_string())),
        }
    }

    pub fn set_list_enabled(
        &self,
        id: &str,
        enabled: bool,
        settings: &Settings,
        extension_rules: &[String],
    ) -> anyhow::Result<()> {
        if let Ok(mut state) = self.list_state.lock() {
            state.insert(id.to_string(), enabled);
        }
        self.rebuild(settings, extension_rules)
    }

    pub fn add_custom_rule(&self, rule: &str, settings: &Settings, extension_rules: &[String]) -> anyhow::Result<()> {
        let rule = rule.trim();
        if rule.is_empty() {
            return Ok(());
        }
        {
            let mut rules = self.custom_rules.lock().unwrap_or_else(|e| e.into_inner());
            if !rules.lines().any(|l| l.trim() == rule) {
                rules.push('\n');
                rules.push_str(rule);
                rules.push('\n');
            }
            std::fs::create_dir_all(self.profile.join("filters"))?;
            std::fs::write(self.profile.join("filters/user.txt"), rules.as_bytes())?;
        }
        self.rebuild(settings, extension_rules)
    }

    pub fn import_filter(&self, path: &Path, settings: &Settings, extension_rules: &[String]) -> anyhow::Result<String> {
        let text = std::fs::read_to_string(path)?;
        if text.len() > 20_000_000 {
            anyhow::bail!("filter list is too large");
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("imported")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect::<String>();
        let id = format!("custom-{}", if name.is_empty() { "list".into() } else { name });
        std::fs::create_dir_all(self.profile.join("filters"))?;
        let dest = self.profile.join("filters").join(format!("{id}.txt"));
        std::fs::write(&dest, text)?;
        if let Ok(mut custom) = self.custom_lists.lock() {
            custom.push(FilterListInfo {
                id: id.clone(),
                name: path.file_name().and_then(|s| s.to_str()).unwrap_or(&id).to_string(),
                description: "Imported filter list".into(),
                enabled: true,
                builtin: false,
            });
        }
        if let Ok(mut state) = self.list_state.lock() {
            state.insert(id.clone(), true);
        }
        self.rebuild(settings, extension_rules)?;
        Ok(id)
    }

    pub fn add_cosmetic(&self, url: &str, selector: &str) -> anyhow::Result<()> {
        let host = host_of(url);
        if host.is_empty() || selector.trim().is_empty() {
            anyhow::bail!("no selector or host");
        }
        let selector = selector.trim().to_string();
        {
            let mut map = self.user_cosmetic.lock().unwrap_or_else(|e| e.into_inner());
            let list = map.entry(host).or_default();
            if !list.contains(&selector) {
                list.push(selector);
            }
        }
        self.save_cosmetic()?;
        Ok(())
    }

    fn save_cosmetic(&self) -> anyhow::Result<()> {
        let map = self.user_cosmetic.lock().map(|m| m.clone()).unwrap_or_default();
        let bytes = serde_json::to_vec_pretty(&map)?;
        std::fs::write(self.profile.join("cosmetic.json"), bytes)?;
        Ok(())
    }

    pub fn allowlist(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .allowlist
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    pub fn start_proxy(self: &Arc<Self>) -> anyhow::Result<u16> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        {
            let mut slot = self.proxy_port.lock().unwrap_or_else(|e| e.into_inner());
            *slot = Some(port);
        }
        let shields = Arc::clone(self);
        let active = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        thread::Builder::new()
            .name("poetry-shields-proxy".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    match stream {
                        Ok(mut stream) => {
                            if active.fetch_add(1, Ordering::SeqCst) >= 128 {
                                active.fetch_sub(1, Ordering::SeqCst);
                                send_simple(&mut stream, 503, "Busy", "Poetry Shields is busy");
                                continue;
                            }
                            let shields = Arc::clone(&shields);
                            let active = std::sync::Arc::clone(&active);
                            thread::spawn(move || {
                                let _ = handle_client(stream, shields);
                                active.fetch_sub(1, Ordering::SeqCst);
                            });
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(port)
    }
}

fn load_cosmetic(profile: &Path) -> HashMap<String, Vec<String>> {
    std::fs::read_to_string(profile.join("cosmetic.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn scan_custom_lists(profile: &Path, state: &HashMap<String, bool>) -> Vec<FilterListInfo> {
    let mut out = Vec::new();
    let dir = profile.join("filters");
    if let Ok(rows) = std::fs::read_dir(dir) {
        for row in rows.flatten() {
            let path = row.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name == "user.txt" || !name.ends_with(".txt") {
                continue;
            }
            let id = name.trim_end_matches(".txt").to_string();
            if id == "easylist" || id == "easyprivacy" || id == "poetry-base" {
                continue;
            }
            out.push(FilterListInfo {
                id: id.clone(),
                name: name.to_string(),
                description: "Imported filter list".into(),
                enabled: state.get(&id).copied().unwrap_or(true),
                builtin: false,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn spawn_engine(
    profile: PathBuf,
    list_state: HashMap<String, bool>,
    custom_lists: Vec<FilterListInfo>,
    extension_rules: Vec<String>,
    user_rules: String,
    test_rules: Option<String>,
) -> (Sender<EngineRequest>, Receiver<Result<(), String>>) {
    let (tx, rx) = mpsc::channel::<EngineRequest>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let _ = thread::Builder::new()
        .name("poetry-adblock-engine".into())
        .spawn(move || {
            let mut engine = match build_engine(
                &profile,
                &list_state,
                &custom_lists,
                &extension_rules,
                &user_rules,
                test_rules.as_deref(),
            ) {
                Ok(engine) => {
                    let _ = ready_tx.send(Ok(()));
                    engine
                }
                Err(e) => {
                    log_line(&profile, &format!("adblock build failed: {e}"));
                    let _ = ready_tx.send(Err(e.to_string()));
                    Engine::default()
                }
            };
            while let Ok(request) = rx.recv() {
                match request {
                    EngineRequest::Block { url, source, request_type, method, reply } => {
                        let blocked = match Request::new(&url, &source, &request_type, &method) {
                            Ok(req) => engine.check_network_request(&req).should_block(),
                            Err(_) => false,
                        };
                        let _ = reply.send(blocked);
                    }
                    EngineRequest::Cosmetic { url, reply } => {
                        let resources = engine.url_cosmetic_resources(&url);
                        let mut selectors: Vec<String> = resources.hide_selectors.into_iter().collect();
                        if !resources.generichide {
                            selectors.extend(GENERIC_COSMETIC.iter().map(|s| s.to_string()));
                        }
                        selectors.sort();
                        selectors.dedup();
                        let css = selectors
                            .iter()
                            .map(|s| format!("{s}{{display:none !important;}}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let _ = reply.send(css);
                    }
                    EngineRequest::Generic { url, classes, ids, reply } => {
                        let resources = engine.url_cosmetic_resources(&url);
                        let css = if resources.generichide {
                            String::new()
                        } else {
                            engine
                                .hidden_class_id_selectors(
                                    classes.iter().map(|s| s.as_str()),
                                    ids.iter().map(|s| s.as_str()),
                                    &resources.exceptions,
                                )
                                .iter()
                                .map(|s| format!("{s}{{display:none !important;}}"))
                                .collect::<Vec<_>>()
                                .join("\n")
                        };
                        let _ = reply.send(css);
                    }
                    EngineRequest::Rebuild {
                        list_state,
                        custom_lists,
                        extension_rules,
                        user_rules,
                        reply,
                    } => {
                        let result = build_engine(
                            &profile,
                            &list_state,
                            &custom_lists,
                            &extension_rules,
                            &user_rules,
                            test_rules.as_deref(),
                        )
                        .map(|next| {
                            engine = next;
                        })
                        .map_err(|e| e.to_string());
                        let _ = reply.send(result);
                    }
                }
            }
        });
    (tx, ready_rx)
}

fn build_engine(
    profile: &Path,
    state: &HashMap<String, bool>,
    custom_lists: &[FilterListInfo],
    extension_rules: &[String],
    user_rules: &str,
    test_rules: Option<&str>,
) -> anyhow::Result<Engine> {
    let mut set = FilterSet::new(false);
    let opts = ParseOptions::default();
    if let Some(test) = test_rules {
        set.add_filter_list(test.to_string(), opts);
        return Ok(Engine::new_with_filter_set(set));
    }
    if state.get("easylist").copied().unwrap_or(true) {
        set.add_filter_list(EASYLIST.to_string(), opts);
    }
    if state.get("easyprivacy").copied().unwrap_or(true) {
        set.add_filter_list(EASYPRIVACY.to_string(), opts);
    }
    if state.get("poetry-base").copied().unwrap_or(true) {
        set.add_filter_list(POETRY_BASE.to_string(), opts);
    }
    for info in custom_lists {
        if state.get(&info.id).copied().unwrap_or(true) {
            if let Ok(text) = std::fs::read_to_string(profile.join("filters").join(format!("{}.txt", info.id))) {
                set.add_filter_list(text, opts);
            }
        }
    }
    for (idx, rules) in extension_rules.iter().enumerate() {
        if !rules.trim().is_empty() {
            let _ = idx;
            set.add_filter_list(rules.clone(), opts);
        }
    }
    if !user_rules.trim().is_empty() {
        set.add_filter_list(user_rules.to_string(), opts);
    }
    Ok(Engine::new_with_filter_set(set))
}

struct ProxyHead {
    method: String,
    target: String,
    version: String,
    headers: Vec<(String, String)>,
}

fn read_head(stream: &mut BufReader<TcpStream>) -> std::io::Result<Option<ProxyHead>> {
    let mut first = String::new();
    let n = stream.read_line(&mut first)?;
    if n == 0 {
        return Ok(None);
    }
    if first.len() > 16_384 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "request line too long"));
    }
    let mut parts = first.trim_end().split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let version = parts.next().unwrap_or("HTTP/1.1").to_string();
    if method.is_empty() || target.is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "bad request"));
    }
    let mut headers = Vec::new();
    let mut total = first.len();
    loop {
        let mut line = String::new();
        let n = stream.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        total += n;
        if total > 65_536 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "headers too large"));
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    Ok(Some(ProxyHead { method, target, version, headers }))
}

fn header<'a>(head: &'a ProxyHead, name: &str) -> Option<&'a str> {
    head.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn request_type_for(head: &ProxyHead) -> &'static str {
    if let Some(dest) = header(head, "sec-fetch-dest") {
        return match dest {
            "document" => "document",
            "iframe" | "frame" => "subdocument",
            "image" => "image",
            "script" => "script",
            "style" => "stylesheet",
            "font" => "font",
            "audio" | "video" => "media",
            "empty" => "other",
            _ => "other",
        };
    }
    if let Some(accept) = header(head, "accept") {
        if accept.contains("text/html") {
            return "document";
        }
        if accept.contains("text/css") {
            return "stylesheet";
        }
        if accept.contains("image/") {
            return "image";
        }
    }
    "other"
}

fn send_simple(stream: &mut TcpStream, code: u16, reason: &str, body: &str) {
    let body = body.as_bytes();
    let _ = write!(
        stream,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_client(mut stream: TcpStream, shields: Arc<Shields>) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(25)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(25)));
    let mut reader = BufReader::new(stream.try_clone()?);
    let Some(head) = read_head(&mut reader)? else {
        return Ok(());
    };

    if head.method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(&head.target, 443);
        if host.is_empty() {
            send_simple(&mut stream, 400, "Bad Request", "Bad proxy target");
            return Ok(());
        }
        if is_loopback(&host) {
            return tunnel(stream, reader, &host, port);
        }
        let source = shields
            .active_url
            .lock()
            .map(|u| u.clone())
            .unwrap_or_default();
        let target = format!("https://{host}:{port}/");
        let method = "CONNECT";
        if shields.should_block(&target, &source, "other", method) {
            send_simple(&mut stream, 403, "Blocked", "Blocked by Poetry Shields");
            return Ok(());
        }
        shields.record_request(0);
        tunnel(stream, reader, &host, port)
    } else {
        let absolute = if head.target.starts_with("http://") || head.target.starts_with("https://") {
            head.target.clone()
        } else {
            let host = header(&head, "host").unwrap_or("");
            if host.is_empty() {
                send_simple(&mut stream, 400, "Bad Request", "Missing Host");
                return Ok(());
            }
            format!("http://{host}{}", head.target)
        };
        let parsed = match url::Url::parse(&absolute) {
            Ok(u) => u,
            Err(_) => {
                send_simple(&mut stream, 400, "Bad Request", "Bad URL");
                return Ok(());
            }
        };
        let host = parsed.host_str().unwrap_or("").to_string();
        if host.is_empty() {
            send_simple(&mut stream, 400, "Bad Request", "Bad host");
            return Ok(());
        }
        if is_loopback(&host) {
            return forward_http(stream, reader, &head, &parsed);
        }
        let source = shields
            .active_url
            .lock()
            .map(|u| u.clone())
            .unwrap_or_default();
        let req_type = request_type_for(&head);
        if shields.should_block(&absolute, &source, req_type, &head.method) {
            send_simple(&mut stream, 403, "Blocked", "Blocked by Poetry Shields");
            return Ok(());
        }
        shields.record_request(0);
        forward_http(stream, reader, &head, &parsed)
    }
}

fn split_host_port(authority: &str, default_port: u16) -> (String, u16) {
    if let Ok(u) = url::Url::parse(&format!("http://{authority}")) {
        (u.host_str().unwrap_or("").to_string(), u.port().unwrap_or(default_port))
    } else {
        (String::new(), default_port)
    }
}

fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host == "127.0.0.1"
        || host == "::1"
        || host.starts_with("127.")
}

fn tunnel(
    mut client: TcpStream,
    reader: BufReader<TcpStream>,
    host: &str,
    port: u16,
) -> std::io::Result<()> {
    let upstream = match TcpStream::connect((host, port)) {
        Ok(s) => s,
        Err(_) => {
            send_simple(&mut client, 502, "Bad Gateway", "Poetry could not reach that host");
            return Ok(());
        }
    };
    let _ = upstream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = upstream.set_write_timeout(Some(Duration::from_secs(60)));
    let _ = client.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = client.set_write_timeout(Some(Duration::from_secs(60)));
    client.write_all(b"HTTP/1.1 200 Connection Established\r\nProxy-Agent: Poetry-Shields\r\n\r\n")?;
    client.flush()?;
    let mut client_read = reader;
    let mut client_write = client.try_clone()?;
    let mut upstream_read = upstream.try_clone()?;
    let mut upstream_write = upstream;
    let c2s = thread::spawn(move || {
        let _ = std::io::copy(&mut client_read, &mut upstream_write);
        let _ = upstream_write.shutdown(std::net::Shutdown::Write);
    });
    let _ = std::io::copy(&mut upstream_read, &mut client_write);
    let _ = client_write.shutdown(std::net::Shutdown::Write);
    let _ = c2s.join();
    Ok(())
}

fn forward_http(
    mut client: TcpStream,
    mut reader: BufReader<TcpStream>,
    head: &ProxyHead,
    parsed: &url::Url,
) -> std::io::Result<()> {
    let host = parsed.host_str().unwrap_or("");
    let port = parsed.port_or_known_default().unwrap_or(80);
    let mut upstream = match TcpStream::connect((host, port)) {
        Ok(s) => s,
        Err(_) => {
            send_simple(&mut client, 502, "Bad Gateway", "Poetry could not reach that host");
            return Ok(());
        }
    };
    let _ = upstream.set_read_timeout(Some(Duration::from_secs(45)));
    let _ = upstream.set_write_timeout(Some(Duration::from_secs(45)));
    let mut path = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path.push('?');
        path.push_str(q);
    }
    let mut request = format!("{} {} {}\r\n", head.method, path, head.version);
    let mut has_host = false;
    for (k, v) in &head.headers {
        if k.eq_ignore_ascii_case("proxy-connection") || k.eq_ignore_ascii_case("proxy-authorization") {
            continue;
        }
        if k.eq_ignore_ascii_case("connection") {
            continue;
        }
        if k.eq_ignore_ascii_case("host") {
            has_host = true;
        }
        request.push_str(k);
        request.push_str(": ");
        request.push_str(v);
        request.push_str("\r\n");
    }
    if !has_host {
        request.push_str(&format!("Host: {host}\r\n"));
    }
    request.push_str("Connection: close\r\n\r\n");
    upstream.write_all(request.as_bytes())?;
    upstream.flush()?;

    // The browser's POST/PUT body lives after the headers we already buffered.
    // Forward it before reading the response, otherwise every plain-HTTP form
    // submission through the filtering proxy reaches the origin empty.
    let chunked = header(head, "transfer-encoding")
        .map(|v| v.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false);
    if chunked {
        copy_chunked_body(&mut reader, &mut upstream)?;
    } else if let Some(len) = header(head, "content-length")
        .and_then(|v| v.trim().parse::<u64>().ok())
    {
        if len > 0 {
            let mut body = reader.by_ref().take(len);
            std::io::copy(&mut body, &mut upstream)?;
        }
    }

    let mut upstream_reader = BufReader::new(upstream.try_clone()?);
    let mut status = String::new();
    if upstream_reader.read_line(&mut status)? == 0 {
        send_simple(&mut client, 502, "Bad Gateway", "Empty response");
        return Ok(());
    }
    client.write_all(status.as_bytes())?;
    let mut total = status.len() as u64;
    loop {
        let mut line = String::new();
        let n = upstream_reader.read_line(&mut line)?;
        if n == 0 {
            client.write_all(b"Connection: close\r\n\r\n")?;
            break;
        }
        total += n as u64;
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            client.write_all(b"Connection: close\r\n\r\n")?;
            break;
        }
        if trimmed.to_ascii_lowercase().starts_with("connection:") {
            continue;
        }
        client.write_all(line.as_bytes())?;
    }
    let copied = std::io::copy(&mut upstream_reader, &mut client)?;
    total += copied;
    let _ = client.flush();
    let _ = reader; // keep the original reader alive for the lifetime of the connection
    let _ = total;
    Ok(())
}

fn copy_chunked_body(
    reader: &mut BufReader<TcpStream>,
    upstream: &mut TcpStream,
) -> std::io::Result<()> {
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let size_text = line.trim().split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16).unwrap_or(0);
        upstream.write_all(line.as_bytes())?;
        if size == 0 {
            // Consume optional trailers up to the terminating blank line.
            loop {
                let mut trailer = String::new();
                if reader.read_line(&mut trailer)? == 0 {
                    break;
                }
                upstream.write_all(trailer.as_bytes())?;
                if trailer == "\r\n" || trailer == "\n" {
                    break;
                }
            }
            break;
        }
        let mut chunk = vec![0u8; size];
        reader.read_exact(&mut chunk)?;
        upstream.write_all(&chunk)?;
        let mut crlf = [0u8; 2];
        reader.read_exact(&mut crlf)?;
        upstream.write_all(&crlf)?;
    }
    upstream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_shields() -> Arc<Shields> {
        Shields::new_test(
            "||ads.example^\n||tracker.example^$third-party\nexample.com##.promo-box\n",
        )
    }

    #[test]
    fn blocks_ad_hosts() {
        let s = test_shields();
        assert!(s.should_block("https://ads.example/banner.js", "https://news.example/", "script", "GET"));
        assert!(!s.should_block("https://news.example/ok.js", "https://news.example/", "script", "GET"));
    }

    #[test]
    fn third_party_tracker() {
        let s = test_shields();
        assert!(s.should_block("https://tracker.example/p.gif", "https://news.example/", "image", "GET"));
        assert!(!s.should_block("https://tracker.example/p.gif", "https://tracker.example/", "image", "GET"));
    }

    #[test]
    fn cosmetic_rules() {
        let s = test_shields();
        let css = s.cosmetic_css("https://example.com/page");
        assert!(css.contains(".promo-box"));
    }

    #[test]
    fn allowlist_bypasses() {
        let s = test_shields();
        s.set_active_url("https://ads.example/");
        s.allow_site("ads.example", true);
        assert!(!s.should_block("https://ads.example/x.js", "https://ads.example/", "script", "GET"));
    }

    #[test]
    fn bundled_lists_block_doubleclick() {
        let mut set = FilterSet::new(false);
        set.add_filter_list(EASYLIST.to_string(), ParseOptions::default());
        set.add_filter_list(EASYPRIVACY.to_string(), ParseOptions::default());
        set.add_filter_list(POETRY_BASE.to_string(), ParseOptions::default());
        let engine = Engine::new_with_filter_set(set);
        let req = Request::new("http://ad.doubleclick.net/", "https://news.example/", "other", "GET").unwrap();
        assert!(engine.check_network_request(&req).should_block());
    }

    #[test]
    fn forwards_http_post_body() {
        let upstream = TcpListener::bind("127.0.0.1:0").unwrap();
        let upstream_port = upstream.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (socket, _) = upstream.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line == "\n" || line.is_empty() {
                    break;
                }
                if line.to_ascii_lowercase().starts_with("content-length:") {
                    len = line.split(':').nth(1).unwrap_or("0").trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body).unwrap();
            let mut writer = socket;
            writer
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .unwrap();
            body
        });

        let client_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client_port = client_listener.local_addr().unwrap().port();
        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", client_port)).unwrap();
            stream.write_all(b"hello").unwrap();
            let mut response = Vec::new();
            stream.read_to_end(&mut response).unwrap();
            response
        });

        let (server_socket, _) = client_listener.accept().unwrap();
        let reader = BufReader::new(server_socket.try_clone().unwrap());
        let head = ProxyHead {
            method: "POST".into(),
            target: "/echo".into(),
            version: "HTTP/1.1".into(),
            headers: vec![
                ("Host".into(), format!("127.0.0.1:{upstream_port}")),
                ("Content-Length".into(), "5".into()),
            ],
        };
        let parsed = url::Url::parse(&format!("http://127.0.0.1:{upstream_port}/echo")).unwrap();
        forward_http(server_socket, reader, &head, &parsed).unwrap();

        assert_eq!(server.join().unwrap(), b"hello");
        let response = client.join().unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200"));
    }
}
