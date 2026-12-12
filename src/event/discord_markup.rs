use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::document::{DISCORD_FLAVOR, is_description};

static DISCORD_ONLY_MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?s)<@!?[0-9]+>|<@&[0-9]+>|<#[0-9]+>|<a?:[A-Za-z0-9_]{2,32}:[0-9]+>",
        r"|<t:-?[0-9]+(?::[tTdDfFsSR])?>|</[^\s:<>]+(?: [^\s:<>]+){0,2}:[0-9]+>",
        r"|\|\|.+?\|\||(?m:^-# )",
    ))
    .expect("discord markup pattern")
});

pub fn uses_discord_only_markup(text: &str) -> bool {
    DISCORD_ONLY_MARKUP.is_match(text)
}

pub fn document_with_discord_flavor_where_certain(document: &Value) -> Option<Value> {
    let components = document.get("components")?.as_array()?;
    let index = components.iter().position(is_description)?;
    let description = &components[index];
    let text = super::document::text_of(description.get("content"))?;
    if description.get("flavor").is_some() || !uses_discord_only_markup(&text) {
        return None;
    }
    let mut written = document.clone();
    written["components"][index]["flavor"] = Value::String(DISCORD_FLAVOR.to_owned());
    Some(written)
}
