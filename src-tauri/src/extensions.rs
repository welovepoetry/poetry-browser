use anyhow::{bail, Context};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const CLEAN_MANIFEST: &str = include_str!("../assets/extensions/poetry-clean/manifest.json");
const CLEAN_CSS: &str = include_str!("../assets/extensions/poetry-clean/clean.css");
const CLEAN_JS: &str = include_str!("../assets/extensions/poetry-clean/clean.js");
const CLEAN_RULES: &str = include_str!("../assets/extensions/poetry-clean/rules.txt");
const CLEAN_PANEL: &str = include_str!("../assets/extensions/poetry-clean/panel.html");

const FOCUS_MANIFEST: &str = include_str!("../assets/extensions/focus/manifest.json");
const FOCUS_CSS: &str = include_str!("../assets/extensions/focus/focus.css");
const FOCUS_PANEL: &str = include_str!("../assets/extensions/focus/panel.html");

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ContentScript {
    pub matches: Vec<String>,
    pub js: Vec<String>,
    pub css: Vec<String>,
    pub run_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Manifest {
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub matches: Vec<String>,
    pub content_scripts: Vec<ContentScript>,
    pub rules: Option<String>,
    pub toolbar: Option<String>,
}

#[derive(Clone)]
pub struct Extension {
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub enabled: bool,
    pub builtin: bool,
    pub error: Option<String>,
    pub js: String,
    pub css: String,
    pub rules: String,
    pub panel_html: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtensionView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub enabled: bool,
    pub builtin: bool,
    pub error: Option<String>,
    pub has_panel: bool,
    pub matches: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtensionPayload {
    pub id: String,
    pub name: String,
    pub js: String,
    pub css: String,
    pub regexes: Vec<String>,
    pub run_at: String,
}

pub struct Extensions {
    root: PathBuf,
    state_path: PathBuf,
    pub list: Vec<Extension>,
    enabled_state: HashMap<String, bool>,
}

impl Extensions {
    pub fn load(profile: &Path) -> Self {
        let root = profile.join("extensions");
        let _ = ensure_bundled(profile);
        let state_path = root.join(".state.json");
        let enabled_state: HashMap<String, bool> = fs::read_to_string(&state_path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut list = Vec::new();
        if let Ok(rows) = fs::read_dir(&root) {
            for row in rows.flatten() {
                let path = row.path();
                if !path.is_dir() {
                    continue;
                }
                if let Some(ext) = load_one(&path, &enabled_state) {
                    list.push(ext);
                }
            }
        }
        list.sort_by(|a, b| a.manifest.name.as_deref().unwrap_or(&a.id).cmp(b.manifest.name.as_deref().unwrap_or(&b.id)));
        Self {
            root,
            state_path,
            list,
            enabled_state,
        }
    }

    pub fn reload(&mut self) -> anyhow::Result<()> {
        let fresh = Extensions::load(self.root.parent().unwrap_or(Path::new(".")));
        self.list = fresh.list;
        self.enabled_state = fresh.enabled_state;
        Ok(())
    }

    pub fn views(&self) -> Vec<ExtensionView> {
        self.list
            .iter()
            .map(|e| ExtensionView {
                id: e.id.clone(),
                name: e.manifest.name.clone().unwrap_or_else(|| e.id.clone()),
                version: e.manifest.version.clone().unwrap_or_else(|| "0.1".into()),
                description: e.manifest.description.clone().unwrap_or_default(),
                author: e.manifest.author.clone().unwrap_or_else(|| "Poetry".into()),
                enabled: e.enabled,
                builtin: e.builtin,
                error: e.error.clone(),
                has_panel: e.panel_html.is_some(),
                matches: e
                    .manifest
                    .content_scripts
                    .iter()
                    .flat_map(|c| c.matches.clone())
                    .collect(),
            })
            .collect()
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> anyhow::Result<()> {
        let Some(ext) = self.list.iter_mut().find(|e| e.id == id) else {
            bail!("extension not found");
        };
        ext.enabled = enabled;
        self.enabled_state.insert(id.to_string(), enabled);
        self.save_state();
        Ok(())
    }

    fn save_state(&self) {
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.enabled_state) {
            let _ = fs::write(&self.state_path, bytes);
        }
    }

    pub fn remove(&mut self, id: &str) -> anyhow::Result<()> {
        let Some(ext) = self.list.iter().find(|e| e.id == id).cloned() else {
            bail!("extension not found");
        };
        if self.root.canonicalize().ok().map(|r| r.join(&ext.id)) != Some(ext.dir.clone()) {
            let canonical_root = self.root.canonicalize()?;
            let canonical_dir = ext.dir.canonicalize()?;
            if !canonical_dir.starts_with(&canonical_root) {
                bail!("refusing to remove a folder outside Poetry's extensions directory");
            }
        }
        fs::remove_dir_all(&ext.dir)?;
        self.enabled_state.remove(id);
        self.save_state();
        self.list.retain(|e| e.id != id);
        Ok(())
    }

    pub fn install_from_dir(&mut self, source: &Path) -> anyhow::Result<String> {
        if !source.is_dir() {
            bail!("choose an extension folder (not a file)");
        }
        let manifest_path = source.join("manifest.json");
        let text = fs::read_to_string(&manifest_path).context("manifest.json is missing")?;
        let manifest: Manifest = serde_json::from_str(&text).context("manifest.json is not valid JSON")?;
        let raw_id = manifest
            .id
            .clone()
            .or_else(|| manifest.name.clone())
            .unwrap_or_else(|| "extension".into());
        let id: String = raw_id
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
            .collect();
        let id = id.trim_matches('-').to_string();
        if id.is_empty() {
            bail!("extension needs a name or id");
        }
        let dest = self.root.join(&id);
        if dest.exists() {
            bail!("an extension with id '{id}' is already installed");
        }
        copy_dir(source, &dest)?;
        self.enabled_state.insert(id.clone(), true);
        self.save_state();
        self.reload()?;
        Ok(id)
    }

    pub fn panel(&self, id: &str) -> Option<(&str, String)> {
        self.list
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.panel_html.as_ref().map(|html| (e.manifest.name.as_deref().unwrap_or(&e.id), html.clone())))
    }

    pub fn payloads(&self) -> Vec<ExtensionPayload> {
        let mut out = Vec::new();
        for ext in &self.list {
            if !ext.enabled || ext.error.is_some() {
                continue;
            }
            for script in &ext.manifest.content_scripts {
                let patterns = if script.matches.is_empty() {
                    ext.manifest.matches.clone()
                } else {
                    script.matches.clone()
                };
                let regexes = patterns.iter().map(|p| pattern_regex(p)).collect();
                out.push(ExtensionPayload {
                    id: ext.id.clone(),
                    name: ext.manifest.name.clone().unwrap_or_else(|| ext.id.clone()),
                    js: ext.js.clone(),
                    css: ext.css.clone(),
                    regexes,
                    run_at: script.run_at.clone().unwrap_or_else(|| "document_end".into()),
                });
            }
        }
        out
    }

    pub fn rules(&self) -> Vec<String> {
        self.list
            .iter()
            .filter(|e| e.enabled)
            .map(|e| e.rules.clone())
            .filter(|r| !r.trim().is_empty())
            .collect()
    }
}

fn load_one(dir: &Path, enabled_state: &HashMap<String, bool>) -> Option<Extension> {
    let manifest_path = dir.join("manifest.json");
    let text = match fs::read_to_string(&manifest_path) {
        Ok(t) => t,
        Err(_) => {
            return Some(Extension {
                id: dir.file_name()?.to_string_lossy().to_string(),
                dir: dir.to_path_buf(),
                manifest: Manifest::default(),
                enabled: false,
                builtin: false,
                error: Some("manifest.json is missing".into()),
                js: String::new(),
                css: String::new(),
                rules: String::new(),
                panel_html: None,
            });
        }
    };
    let manifest: Manifest = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(e) => {
            return Some(Extension {
                id: dir.file_name()?.to_string_lossy().to_string(),
                dir: dir.to_path_buf(),
                manifest: Manifest::default(),
                enabled: false,
                builtin: false,
                error: Some(format!("manifest.json: {e}")),
                js: String::new(),
                css: String::new(),
                rules: String::new(),
                panel_html: None,
            });
        }
    };
    let id = manifest
        .id
        .clone()
        .unwrap_or_else(|| dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
    let builtin = id == "poetry-clean" || id == "focus";
    let mut js = String::new();
    let mut css = String::new();
    let mut errors = Vec::new();
    for script in &manifest.content_scripts {
        for file in &script.js {
            match read_asset_file(&dir, file) {
                Some(t) => {
                    js.push_str("\n/* ");
                    js.push_str(file);
                    js.push_str(" */\n");
                    js.push_str(&t);
                }
                None => errors.push(format!("missing {file}")),
            }
        }
        for file in &script.css {
            match read_asset_file(&dir, file) {
                Some(t) => {
                    css.push_str("\n/* ");
                    css.push_str(file);
                    css.push_str(" */\n");
                    css.push_str(&t);
                }
                None => errors.push(format!("missing {file}")),
            }
        }
    }
    let rules = manifest
        .rules
        .as_ref()
        .and_then(|f| read_asset_file(&dir, f))
        .unwrap_or_default();
    let panel_html = manifest
        .toolbar
        .as_ref()
        .and_then(|f| read_asset_file(&dir, f));
    Some(Extension {
        id: id.clone(),
        dir: dir.to_path_buf(),
        manifest,
        enabled: enabled_state.get(&id).copied().unwrap_or(true),
        builtin,
        error: if errors.is_empty() { None } else { Some(errors.join(", ")) },
        js,
        css,
        rules,
        panel_html,
    })
}

fn read_asset_file(dir: &Path, name: &str) -> Option<String> {
    use std::path::Component;
    let rel = Path::new(name);
    if rel.as_os_str().is_empty()
        || rel.is_absolute()
        || rel.components().any(|part| !matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let root = fs::canonicalize(dir).ok()?;
    let full = fs::canonicalize(dir.join(rel)).ok()?;
    if !full.starts_with(&root) {
        return None;
    }
    fs::read_to_string(full).ok()
}

fn ensure_bundled(profile: &Path) -> anyhow::Result<()> {
    let root = profile.join("extensions");
    fs::create_dir_all(&root)?;
    let marker = root.join(".bundled-v1");
    if marker.exists() {
        return Ok(());
    }
    let clean = root.join("poetry-clean");
    fs::create_dir_all(&clean)?;
    fs::write(clean.join("manifest.json"), CLEAN_MANIFEST)?;
    fs::write(clean.join("clean.css"), CLEAN_CSS)?;
    fs::write(clean.join("clean.js"), CLEAN_JS)?;
    fs::write(clean.join("rules.txt"), CLEAN_RULES)?;
    fs::write(clean.join("panel.html"), CLEAN_PANEL)?;
    let focus = root.join("focus");
    fs::create_dir_all(&focus)?;
    fs::write(focus.join("manifest.json"), FOCUS_MANIFEST)?;
    fs::write(focus.join("focus.css"), FOCUS_CSS)?;
    fs::write(focus.join("panel.html"), FOCUS_PANEL)?;
    fs::write(marker, b"1")?;
    Ok(())
}

fn copy_dir(source: &Path, dest: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(dest)?;
    for row in fs::read_dir(source)? {
        let row = row?;
        let path = row.path();
        let target = dest.join(row.file_name());
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else if path.is_file() {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

fn pattern_regex(pattern: &str) -> String {
    if pattern == "<all_urls>" {
        return "^https?://".into();
    }
    let mut out = String::from("^");
    for ch in pattern.chars() {
        if ch == '*' {
            out.push_str(".*");
        } else {
            out.push_str(&regex::escape(&ch.to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(pattern_regex("<all_urls>"), "^https?://");
        assert!(regex::Regex::new(&pattern_regex("*://*.example.com/*")).unwrap().is_match("https://news.example.com/a"));
        assert!(!regex::Regex::new(&pattern_regex("https://example.com/*")).unwrap().is_match("https://other.com/"));
    }

    #[test]
    fn bundled_extensions_load() {
        let dir = std::env::temp_dir().join(format!("poetry-ext-test-{}", crate::model::random_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        let ext = Extensions::load(&dir);
        assert_eq!(ext.list.len(), 2);
        assert!(ext.list.iter().any(|e| e.id == "poetry-clean"));
        assert!(ext.rules().iter().any(|r| r.contains("hotjar")));
    }

    #[test]
    fn extension_assets_cannot_escape_their_folder() {
        let dir = std::env::temp_dir().join(format!("poetry-ext-path-{}", crate::model::random_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("inside.css"), "body{}").unwrap();
        assert_eq!(read_asset_file(&dir, "inside.css").as_deref(), Some("body{}"));
        assert!(read_asset_file(&dir, "../outside.css").is_none());
        let absolute = dir.join("inside.css");
        assert!(read_asset_file(&dir, &absolute.to_string_lossy()).is_none());
    }
}
