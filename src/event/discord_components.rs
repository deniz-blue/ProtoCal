use serde_json::{Value, json};
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, UserMarker},
};

use super::{
    document::is_description,
    resolved_objects::{RESOLVED_TYPE, ResolvedGuild, ResolvedMember, ResolvedUser},
};

pub const ORGANIZER_TYPE: &str = "lt.tsx.protocal.organizer#0";
pub const SOURCE_TYPE: &str = "directory.evnt.component.source#0";
const DISCORD_CHANNEL_URL: &str = "https://discord.com/channels/";

fn is_of_type(component: &Value, component_type: &str) -> bool {
    component.get("$type").and_then(Value::as_str) == Some(component_type)
}

fn components_of(document: &Value) -> &[Value] {
    document.get("components").and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

pub fn resolved_component_of(document: &Value) -> Option<&Value> {
    components_of(document).iter().find(|component| is_of_type(component, RESOLVED_TYPE))
}

pub fn event_source_url(guild_id: Id<GuildMarker>, thread_id: Id<ChannelMarker>) -> String {
    format!("{DISCORD_CHANNEL_URL}{guild_id}/{thread_id}")
}

fn is_discord_source(component: &Value) -> bool {
    is_of_type(component, SOURCE_TYPE) && component.get("url").and_then(Value::as_str).is_some_and(|url| url.starts_with(DISCORD_CHANNEL_URL))
}

pub fn organizers_of_document(document: &Value) -> Vec<Id<UserMarker>> {
    let organizers = components_of(document).iter().filter(|component| is_of_type(component, ORGANIZER_TYPE));
    organizers
        .filter_map(|component| Id::new_checked(component.get("user_id")?.as_str()?.parse().ok()?))
        .collect()
}

pub fn lacks_discord_components(document: &Value, organizers: &[Id<UserMarker>], source_url: &str, thread_id: Id<ChannelMarker>) -> bool {
    let organizer_components = components_of(document).iter().filter(|component| is_of_type(component, ORGANIZER_TYPE)).count();
    let sources: Vec<&str> = components_of(document).iter().filter(|component| is_discord_source(component)).filter_map(|component| component["url"].as_str()).collect();
    let resolved = resolved_component_of(document);
    let lists_thread = resolved.is_some_and(|resolved| resolved["channels"].get(thread_id.to_string()).is_some());
    let has_guild = resolved.is_some_and(|resolved| resolved["guild"].is_object());
    organizers_of_document(document) != organizers
        || organizer_components != organizers.len()
        || sources != [source_url]
        || !lists_thread
        || !has_guild
}

pub fn document_with_discord_components(document: &Value, organizers: &[Id<UserMarker>], source_url: &str, resolved: Option<Value>) -> Value {
    let ours = |component: &Value| is_of_type(component, RESOLVED_TYPE) || is_of_type(component, ORGANIZER_TYPE) || is_discord_source(component);
    let mut components: Vec<Value> = components_of(document).iter().filter(|component| !ours(component)).cloned().collect();
    let first_ours = components.iter().position(is_description).map_or(0, |index| index + 1);
    let organizer_components = organizers.iter().map(|id| json!({ "$type": ORGANIZER_TYPE, "user_id": id.to_string() }));
    let source = json!({ "$type": SOURCE_TYPE, "url": source_url });
    let written: Vec<Value> = resolved.into_iter().chain(organizer_components).chain([source]).collect();
    components.splice(first_ours..first_ours, written);
    let mut written_document = document.clone();
    if let Some(fields) = written_document.as_object_mut() {
        fields.insert("components".to_owned(), Value::Array(components));
    }
    written_document
}

pub fn document_with_refreshed_member(document: &Value, user: &ResolvedUser, member: &ResolvedMember) -> Option<Value> {
    let key = user.id.to_string();
    let lists_user = |component: &Value| is_of_type(component, RESOLVED_TYPE) && component.get("users").and_then(|users| users.get(&key)).is_some();
    let index = components_of(document).iter().position(lists_user)?;
    let (new_user, new_member) = (serde_json::to_value(user).ok()?, serde_json::to_value(member).ok()?);
    let mut refreshed = document["components"][index].clone();
    let unchanged = refreshed["users"][&key] == new_user && refreshed["members"][&key] == new_member;
    if unchanged {
        return None;
    }
    refreshed["users"][&key] = new_user;
    if !refreshed["members"].is_object() {
        refreshed["members"] = json!({});
    }
    refreshed["members"][&key] = new_member;
    let mut written = document.clone();
    written["components"][index] = refreshed;
    Some(written)
}

pub fn document_with_refreshed_guild(document: &Value, guild: &ResolvedGuild) -> Option<Value> {
    let index = components_of(document).iter().position(|component| is_of_type(component, RESOLVED_TYPE))?;
    let new_guild = serde_json::to_value(guild).ok()?;
    if document["components"][index]["guild"] == new_guild {
        return None;
    }
    let mut written = document.clone();
    written["components"][index]["guild"] = new_guild;
    Some(written)
}
