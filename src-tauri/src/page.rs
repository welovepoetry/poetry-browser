use serde::Serialize;

use crate::extensions::ExtensionPayload;

#[derive(Debug, Clone, Serialize)]
pub struct PageConfig {
    pub tab_id: u64,
    pub token: String,
    pub endpoint: String,
    pub mode: String,
    pub cosmetic: String,
    pub extensions: Vec<ExtensionPayload>,
    pub ai_hidden: bool,
    pub custom_css: String,
    pub version: String,
    pub tab_title: String,
}

const PAGE_BRIDGE: &str = include_str!("../assets/page_bridge.js");

pub fn init_script(config: &PageConfig) -> String {
    let json = serde_json::to_string(config).unwrap_or_else(|_| "{}".into());
    PAGE_BRIDGE.replace("__POETRY_CONFIG__", &json)
}
