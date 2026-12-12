use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
    sync::LazyLock,
};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, RoleMarker, UserMarker},
};

pub const RESOLVED_TYPE: &str = "lt.tsx.protocal.discord.resolved#0";

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(@&|@!|@|#)([0-9]{1,20})>").expect("mention pattern"));

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferencedIds {
    pub users: BTreeSet<Id<UserMarker>>,
    pub roles: BTreeSet<Id<RoleMarker>>,
    pub channels: BTreeSet<Id<ChannelMarker>>,
}

impl ReferencedIds {
    pub fn mentioned_in(text: &str) -> Self {
        let mut ids = Self::default();
        for found in MENTION.captures_iter(text) {
            let Ok(number) = found[2].parse::<u64>() else {
                continue;
            };
            match &found[1] {
                "@&" => ids.roles.extend(Id::new_checked(number)),
                "#" => ids.channels.extend(Id::new_checked(number)),
                _ => ids.users.extend(Id::new_checked(number)),
            }
        }
        ids
    }

    pub fn with(mut self, other: Self) -> Self {
        self.users.extend(other.users);
        self.roles.extend(other.roles);
        self.channels.extend(other.channels);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedGuild {
    pub id: Id<GuildMarker>,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedUser {
    pub id: Id<UserMarker>,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedMember {
    pub nick: Option<String>,
    pub avatar: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRole {
    pub id: Id<RoleMarker>,
    pub name: String,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedChannel {
    pub id: Id<ChannelMarker>,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Id<ChannelMarker>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedObjects {
    pub guild: Option<ResolvedGuild>,
    pub users: BTreeMap<Id<UserMarker>, ResolvedUser>,
    pub members: BTreeMap<Id<UserMarker>, ResolvedMember>,
    pub roles: BTreeMap<Id<RoleMarker>, ResolvedRole>,
    pub channels: BTreeMap<Id<ChannelMarker>, ResolvedChannel>,
}

fn keyed_by_id<K: Display, V: Serialize>(entries: &BTreeMap<K, V>) -> Value {
    let keyed: Map<String, Value> = entries
        .iter()
        .map(|(id, entry)| (id.to_string(), serde_json::to_value(entry).unwrap_or(Value::Null)))
        .collect();
    Value::Object(keyed)
}

fn entries_of<K: Ord, V: serde::de::DeserializeOwned>(
    component: &Value,
    name: &str,
    key_of: impl Fn(&str) -> Option<K>,
) -> BTreeMap<K, V> {
    let entries = component.get(name).and_then(Value::as_object).into_iter().flatten();
    entries
        .filter_map(|(key, entry)| Some((key_of(key)?, serde_json::from_value(entry.clone()).ok()?)))
        .collect()
}

fn id_of<T>(key: &str) -> Option<Id<T>> {
    Id::new_checked(key.parse().ok()?)
}

impl ResolvedObjects {
    pub fn of_component(component: &Value) -> Self {
        Self {
            guild: component.get("guild").and_then(|guild| serde_json::from_value(guild.clone()).ok()),
            users: entries_of(component, "users", id_of),
            members: entries_of(component, "members", id_of),
            roles: entries_of(component, "roles", id_of),
            channels: entries_of(component, "channels", id_of),
        }
    }

    pub fn referenced_ids(&self) -> ReferencedIds {
        ReferencedIds {
            users: self.users.keys().copied().collect(),
            roles: self.roles.keys().copied().collect(),
            channels: self.channels.keys().copied().collect(),
        }
    }

    pub fn component(&self, guild_id: Id<GuildMarker>) -> Option<Value> {
        let maps = [
            ("users", keyed_by_id(&self.users), self.users.is_empty()),
            ("members", keyed_by_id(&self.members), self.members.is_empty()),
            ("roles", keyed_by_id(&self.roles), self.roles.is_empty()),
            ("channels", keyed_by_id(&self.channels), self.channels.is_empty()),
        ];
        let mut component = Map::from_iter([
            ("$type".to_owned(), json!(RESOLVED_TYPE)),
            ("guild_id".to_owned(), json!(guild_id.to_string())),
        ]);
        let filled: Vec<_> = maps.into_iter().filter(|(_, _, empty)| !empty).collect();
        if filled.is_empty() {
            return None;
        }
        if let Some(guild) = &self.guild {
            component.insert("guild".to_owned(), serde_json::to_value(guild).unwrap_or(Value::Null));
        }
        component.extend(filled.into_iter().map(|(name, entries, _)| (name.to_owned(), entries)));
        Some(Value::Object(component))
    }
}
