use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CHROME_HEIGHT: f64 = 108.0;
pub const BOOKMARKS_HEIGHT: f64 = 30.0;
pub const DEFAULT_SEARCH: &str = "https://search.brave.com/search?q=%s";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Lightweight,
    Normal,
    Speed,
}

impl Default for Mode {
    fn default() -> Self {
        Mode::Normal
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NewTabPrefs {
    pub clock: bool,
    pub greeting: bool,
    pub search: bool,
    pub top_sites: bool,
    pub modes: bool,
    pub shields: bool,
    pub quote: bool,
}

impl Default for NewTabPrefs {
    fn default() -> Self {
        Self {
            clock: true,
            greeting: true,
            search: true,
            top_sites: true,
            modes: true,
            shields: true,
            quote: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Wallpaper {
    /// aurora | ink | grid | paper | image | video | none
    pub kind: String,
    pub path: Option<String>,
    pub fit: String,
    pub dim: f64,
    pub blur: f64,
    pub paused: bool,
}

impl Default for Wallpaper {
    fn default() -> Self {
        Self {
            kind: "aurora".into(),
            path: None,
            fit: "cover".into(),
            dim: 0.28,
            blur: 0.0,
            paused: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub combo: String,
    pub accent: String,
    pub custom_colors: Option<CustomColors>,
    pub density: String,
    pub radius: f64,
    pub font_scale: f64,
    pub tab_style: String,
    pub bookmarks_bar: bool,
    pub motion: bool,
    pub wallpaper: Wallpaper,
    pub newtab: NewTabPrefs,
    pub search_engine: String,
    pub brave_ai_hidden: bool,
    pub mode: Mode,
    pub shields_enabled: bool,
    pub shield_lists: std::collections::HashMap<String, bool>,
    pub shields_allowlist: Vec<String>,
    pub autolock_minutes: u64,
    pub custom_css: String,
    pub proxy_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomColors {
    pub primary: String,
    pub secondary: String,
    pub accent: String,
    pub background: String,
}

impl Default for Settings {
    fn default() -> Self {
        let mut lists = std::collections::HashMap::new();
        lists.insert("easylist".to_string(), true);
        lists.insert("easyprivacy".to_string(), true);
        lists.insert("poetry-base".to_string(), true);
        Self {
            theme: "ink".into(),
            combo: "royal-violet".into(),
            accent: "#540569".into(),
            custom_colors: None,
            density: "cozy".into(),
            radius: 16.0,
            font_scale: 1.0,
            tab_style: "soft".into(),
            bookmarks_bar: false,
            motion: true,
            wallpaper: Wallpaper::default(),
            newtab: NewTabPrefs::default(),
            search_engine: DEFAULT_SEARCH.into(),
            brave_ai_hidden: true,
            mode: Mode::Normal,
            shields_enabled: true,
            shield_lists: lists,
            shields_allowlist: Vec::new(),
            autolock_minutes: 5,
            custom_css: String::new(),
            proxy_enabled: true,
        }
    }
}

impl Settings {
    pub fn load(profile: &Path) -> Self {
        let path = profile.join("settings.json");
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                log_line(profile, &format!("settings parse failed: {e}"));
                Settings::default()
            }),
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self, profile: &Path) -> anyhow::Result<()> {
        atomic_write(&profile.join("settings.json"), serde_json::to_vec_pretty(self)?.as_slice())
    }

    pub fn chrome_height(&self) -> f64 {
        CHROME_HEIGHT + if self.bookmarks_bar { BOOKMARKS_HEIGHT } else { 0.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SessionFile {
    pub tabs: Vec<SessionTab>,
    pub active: usize,
}

impl SessionFile {
    pub fn load(profile: &Path) -> Self {
        fs::read_to_string(profile.join("session.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, profile: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = atomic_write(&profile.join("session.json"), &bytes);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub time: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub entries: Vec<HistoryEntry>,
}

impl History {
    pub fn load(profile: &Path) -> Self {
        fs::read_to_string(profile.join("history.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, profile: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = atomic_write(&profile.join("history.json"), &bytes);
        }
    }

    pub fn add(&mut self, url: &str, title: &str) {
        if url.is_empty() || url.starts_with("poetry://") {
            return;
        }
        if let Some(last) = self.entries.first() {
            if last.url == url && now_ms().saturating_sub(last.time) < 10_000 {
                return;
            }
        }
        self.entries.insert(
            0,
            HistoryEntry {
                url: url.to_string(),
                title: if title.is_empty() { host_of(url) } else { title.to_string() },
                time: now_ms(),
            },
        );
        if self.entries.len() > 3000 {
            self.entries.truncate(3000);
        }
    }

    pub fn top_sites(&self, limit: usize) -> Vec<TopSite> {
        use std::collections::HashMap;
        let mut map: HashMap<String, (String, u32)> = HashMap::new();
        for entry in &self.entries {
            if let Some(host) = host_of_opt(&entry.url) {
                if host.is_empty() || host == "localhost" || host.parse::<std::net::IpAddr>().is_ok() {
                    continue;
                }
                let slot = map.entry(host.clone()).or_insert((entry.url.clone(), 0));
                slot.1 += 1;
                if entry.time > 0 {
                    slot.0 = entry.url.clone();
                }
            }
        }
        let mut rows: Vec<(String, String, u32)> =
            map.into_iter().map(|(h, (u, n))| (h, u, n)).collect();
        rows.sort_by(|a, b| b.2.cmp(&a.2));
        rows.into_iter()
            .take(limit)
            .map(|(host, url, _)| TopSite {
                title: host.clone(),
                host,
                url,
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopSite {
    pub title: String,
    pub host: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    pub added: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmarks {
    pub entries: Vec<Bookmark>,
}

impl Bookmarks {
    pub fn load(profile: &Path) -> Self {
        fs::read_to_string(profile.join("bookmarks.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, profile: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = atomic_write(&profile.join("bookmarks.json"), &bytes);
        }
    }

    pub fn contains(&self, url: &str) -> bool {
        self.entries.iter().any(|b| b.url == url)
    }

    pub fn toggle(&mut self, url: &str, title: &str) -> bool {
        if let Some(pos) = self.entries.iter().position(|b| b.url == url) {
            self.entries.remove(pos);
            false
        } else {
            self.entries.insert(
                0,
                Bookmark {
                    url: url.to_string(),
                    title: if title.is_empty() { host_of(url) } else { title.to_string() },
                    added: now_ms(),
                },
            );
            true
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedNav {
    pub url: String,
    pub input: String,
    pub allow_ai: bool,
    pub internal: Option<String>,
}

fn has_ai_token(input: &str) -> (String, bool) {
    let mut ai = false;
    let mut kept = Vec::new();
    for token in input.split_whitespace() {
        if token.eq_ignore_ascii_case("+ai") {
            ai = true;
        } else {
            kept.push(token);
        }
    }
    (kept.join(" "), ai)
}

fn parse_http_url(raw: &str) -> Option<Url> {
    let mut candidate = raw.to_string();
    if !raw.contains("://") {
        if raw.starts_with("localhost") || raw.starts_with("127.") || raw.starts_with("[::1]") {
            candidate = format!("http://{raw}");
        } else {
            let first = raw.split('/').next().unwrap_or("");
            if first.contains('.') && !first.ends_with('.') {
                candidate = format!("https://{raw}");
            } else {
                return None;
            }
        }
    }
    let url = Url::parse(&candidate).ok()?;
    match url.scheme() {
        "http" | "https" => Some(url),
        _ => None,
    }
}

pub fn parse_navigation(input: &str, search_template: &str) -> ParsedNav {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return ParsedNav {
            url: String::new(),
            input: String::new(),
            allow_ai: false,
            internal: None,
        };
    }
    if let Some(rest) = trimmed.strip_prefix("poetry://") {
        let panel = rest.trim_matches('/').to_string();
        return ParsedNav {
            url: String::new(),
            input: trimmed.to_string(),
            allow_ai: false,
            internal: Some(if panel.is_empty() { "newtab".into() } else { panel }),
        };
    }
    if let Some(url) = parse_http_url(trimmed) {
        return ParsedNav {
            url: url.to_string(),
            input: trimmed.to_string(),
            allow_ai: false,
            internal: None,
        };
    }
    let (query, allow_ai) = has_ai_token(trimmed);
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let template = if search_template.contains("%s") {
        search_template.to_string()
    } else {
        DEFAULT_SEARCH.to_string()
    };
    let mut url = template.replacen("%s", &encoded, 1);
    if allow_ai {
        url.push_str(if url.contains('?') { "&poetry_ai=1" } else { "?poetry_ai=1" });
    }
    ParsedNav {
        url,
        input: trimmed.to_string(),
        allow_ai,
        internal: None,
    }
}

pub fn host_of(url: &str) -> String {
    host_of_opt(url).unwrap_or_default()
}

pub fn host_of_opt(url: &str) -> Option<String> {
    Url::parse(url).ok().and_then(|u| u.host_str().map(|s| s.to_string()))
}

pub fn is_secure(url: &str) -> bool {
    Url::parse(url).map(|u| u.scheme() == "https").unwrap_or(false)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    let mut out = String::with_capacity(bytes * 2);
    for b in buf {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("dat")
    ));
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn ensure_dirs(profile: &Path) -> anyhow::Result<()> {
    for dir in ["wallpapers", "extensions", "filters", "cache"] {
        fs::create_dir_all(profile.join(dir))?;
    }
    Ok(())
}

pub fn log_line(profile: &Path, message: &str) {
    let _ = fs::create_dir_all(profile);
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(profile.join("poetry.log"))
    {
        let ts = now_ms();
        let _ = writeln!(file, "[{ts}] {message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_brave_search_and_ai() {
        let p = parse_navigation("+ai best laptops", DEFAULT_SEARCH);
        assert!(p.allow_ai);
        assert!(p.url.starts_with("https://search.brave.com/search?q=best+laptops"));
        assert!(p.url.ends_with("&poetry_ai=1"));
        assert_eq!(p.input, "+ai best laptops");
    }

    #[test]
    fn ai_token_does_not_break_urls() {
        let p = parse_navigation("https://example.com/a+ai", DEFAULT_SEARCH);
        assert!(!p.allow_ai);
        assert_eq!(p.url, "https://example.com/a+ai");
    }

    #[test]
    fn plain_domains_become_https() {
        let p = parse_navigation("wikipedia.org", DEFAULT_SEARCH);
        assert_eq!(p.url, "https://wikipedia.org/");
    }

    #[test]
    fn internal_panels() {
        let p = parse_navigation("poetry://settings", DEFAULT_SEARCH);
        assert_eq!(p.internal.as_deref(), Some("settings"));
    }

    #[test]
    fn bookmarks_toggle() {
        let mut b = Bookmarks::default();
        assert!(b.toggle("https://example.com", "Example"));
        assert!(b.contains("https://example.com"));
        assert!(!b.toggle("https://example.com", "Example"));
        assert!(!b.contains("https://example.com"));
    }
}
