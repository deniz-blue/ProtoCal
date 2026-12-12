use serde_json::Value;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, RoleMarker, UserMarker},
};

use super::Bot;
use crate::{
    discord::{
        cache::{CachedChannel, color_of},
        member_cache::CachedMember,
    },
    event::{
        discord_components::{document_with_discord_components, event_source_url, lacks_discord_components, resolved_component_of},
        discord_markup::document_with_discord_flavor_where_certain,
        document::discord_description_of,
        resolved_objects::{ReferencedIds, ResolvedChannel, ResolvedGuild, ResolvedObjects, ResolvedRole},
    },
};

fn resolved_channel_of(channel: &CachedChannel) -> ResolvedChannel {
    ResolvedChannel { id: channel.id, name: channel.name.clone(), kind: u8::from(channel.kind), parent_id: channel.parent_id }
}

impl Bot {
    async fn resolved_guild(&self, guild_id: Id<GuildMarker>) -> Option<ResolvedGuild> {
        if let Some(guild) = self.cache.guild(guild_id) {
            return Some(ResolvedGuild { id: guild.id, name: guild.name, icon: guild.icon });
        }
        let guild = self.http.guild(guild_id).await.ok()?.model().await.ok()?;
        Some(ResolvedGuild { id: guild.id, icon: guild.icon.map(|hash| hash.to_string()), name: guild.name })
    }

    async fn member_of_guild(&self, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> Option<CachedMember> {
        if let Some(member) = self.members.get(guild_id, user_id) {
            return Some(member);
        }
        let member = self.http.guild_member(guild_id, user_id).await.ok()?.model().await.ok()?;
        let cached = CachedMember::of(&member);
        self.members.insert(guild_id, cached.clone());
        Some(cached)
    }

    async fn resolved_role(&self, guild_id: Id<GuildMarker>, role_id: Id<RoleMarker>) -> Option<ResolvedRole> {
        if let Some(role) = self.cache.role(guild_id, role_id) {
            return Some(ResolvedRole { id: role.id, name: role.name, color: role.color });
        }
        let role = self.http.role(guild_id, role_id).await.ok()?.model().await.ok()?;
        Some(ResolvedRole { id: role.id, color: color_of(&role), name: role.name })
    }

    async fn resolved_channel(&self, guild_id: Id<GuildMarker>, channel_id: Id<ChannelMarker>) -> Option<ResolvedChannel> {
        self.channel(channel_id).await.filter(|channel| channel.guild_id == guild_id).map(|channel| resolved_channel_of(&channel))
    }

    async fn resolved_objects_of(&self, guild_id: Id<GuildMarker>, ids: &ReferencedIds, previous: &ResolvedObjects) -> ResolvedObjects {
        let guild = self.resolved_guild(guild_id).await.or_else(|| previous.guild.clone());
        let mut resolved = ResolvedObjects { guild, ..Default::default() };
        for &user_id in &ids.users {
            match self.member_of_guild(guild_id, user_id).await {
                Some(found) => {
                    resolved.users.insert(user_id, found.user);
                    resolved.members.insert(user_id, found.member);
                }
                None => {
                    resolved.users.extend(previous.users.get(&user_id).map(|user| (user_id, user.clone())));
                    resolved.members.extend(previous.members.get(&user_id).map(|member| (user_id, member.clone())));
                }
            }
        }
        for &role_id in &ids.roles {
            let found = self.resolved_role(guild_id, role_id).await.or_else(|| previous.roles.get(&role_id).cloned());
            resolved.roles.extend(found.map(|role| (role_id, role)));
        }
        for &channel_id in &ids.channels {
            let found = self.resolved_channel(guild_id, channel_id).await.or_else(|| previous.channels.get(&channel_id).cloned());
            resolved.channels.extend(found.map(|channel| (channel_id, channel)));
        }
        resolved
    }

    pub async fn document_with_discord_objects(&self, thread: &CachedChannel, organizers: &[Id<UserMarker>], document: &Value) -> Value {
        let previous = resolved_component_of(document).map(ResolvedObjects::of_component).unwrap_or_default();
        let described = match discord_description_of(document) {
            Some(text) => ReferencedIds::mentioned_in(&text),
            None => previous.referenced_ids(),
        };
        let event_ids = ReferencedIds {
            users: organizers.iter().copied().collect(),
            channels: thread.parent_id.into_iter().collect(),
            ..Default::default()
        };
        let mut resolved = self.resolved_objects_of(thread.guild_id, &described.with(event_ids), &previous).await;
        resolved.channels.insert(thread.id, resolved_channel_of(thread));
        let source_url = event_source_url(thread.guild_id, thread.id);
        document_with_discord_components(document, organizers, &source_url, resolved.component(thread.guild_id))
    }

    pub async fn add_discord_objects_to_events_lacking_them(&self) -> anyhow::Result<()> {
        for event in self.db.all_events()? {
            let flavored = document_with_discord_flavor_where_certain(&event.document);
            let current = flavored.clone().unwrap_or_else(|| event.document.clone());
            let source_url = event_source_url(event.guild_id, event.thread_id);
            let thread = match lacks_discord_components(&current, &event.organizers, &source_url, event.thread_id) {
                true => self.channel(event.thread_id).await.filter(|thread| thread.guild_id == event.guild_id),
                false => None,
            };
            let document = match thread {
                Some(thread) => self.document_with_discord_objects(&thread, &event.organizers, &current).await,
                None => current,
            };
            if document != event.document {
                self.db.describe_event(event.thread_id, &document, event.updated_at)?;
                tracing::info!(thread = %event.thread_id, "Event document filled in by the startup backfill");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use twilight_http::Client;
    use twilight_model::{channel::ChannelType, gateway::payload::incoming::{GuildUpdate, MemberUpdate}, id::Id};

    use super::Bot;
    use crate::{
        config::test_links,
        db::Database,
        discord::{
            cache::CachedChannel,
            fixtures::{GUILD, STAFF_ROLE, forum, guild},
            member_cache::CachedMember,
        },
        event::{
            discord_components::{event_source_url, lacks_discord_components, organizers_of_document},
            resolved_objects::{ResolvedMember, ResolvedObjects, ResolvedUser},
        },
        records::EventPost,
    };

    const FORUM: u64 = 20;
    const THREAD: u64 = 30;

    pub fn bot() -> Bot {
        let unreachable = Client::builder().proxy("127.0.0.1:9".to_owned(), true).build();
        let bot = Bot::new(unreachable, Id::new(1), Id::new(2), Database::in_memory(), test_links());
        bot.cache.insert_guild(guild());
        bot.cache.insert_channel(forum(FORUM, "events", vec![]));
        bot.cache.insert_channel(thread("Bar meet"));
        bot.members.insert(Id::new(GUILD), member(1001, "snek", Some("Snekky")));
        bot.members.insert(Id::new(GUILD), member(1002, "fox", None));
        bot.members.insert(Id::new(GUILD), member(1004, "unmentioned", None));
        bot
    }

    pub fn thread(name: &str) -> CachedChannel {
        CachedChannel { id: Id::new(THREAD), kind: ChannelType::PublicThread, parent_id: Some(Id::new(FORUM)), ..forum(THREAD, name, vec![]) }
    }

    fn member(id: u64, username: &str, nick: Option<&str>) -> CachedMember {
        CachedMember {
            user: ResolvedUser { id: Id::new(id), username: username.to_owned(), global_name: Some(username.to_uppercase()), avatar: None },
            member: ResolvedMember { nick: nick.map(str::to_owned), avatar: Some("a_hash".to_owned()) },
        }
    }

    pub fn described(text: &str) -> Value {
        json!({
            "v": "0.2",
            "id": "urn:uuid:1",
            "name": { "und": "Bar meet" },
            "components": [{ "$type": "directory.evnt.text.markdown#0", "flavor": "discord", "content": { "und": text } }],
        })
    }

    pub fn resolved_of(document: &Value) -> &Value {
        document["components"].as_array().unwrap().iter().find(|component| component["$type"] == "lt.tsx.protocal.discord.resolved#0").unwrap()
    }

    async fn written(bot: &Bot, text: &str) -> Value {
        bot.document_with_discord_objects(&thread("Bar meet"), &[Id::new(1001)], &described(text)).await
    }

    #[tokio::test]
    async fn the_resolved_component_has_the_shape_of_discords_resolved_with_partial_objects_keyed_by_id() {
        let text = format!("<@1002> <@&{STAFF_ROLE}> <#{FORUM}>");
        let document = written(&bot(), &text).await;
        assert_eq!(
            resolved_of(&document),
            &json!({
                "$type": "lt.tsx.protocal.discord.resolved#0",
                "guild_id": "1",
                "guild": { "id": "1", "name": "haj house", "icon": "abc123" },
                "users": {
                    "1001": { "id": "1001", "username": "snek", "global_name": "SNEK", "avatar": null },
                    "1002": { "id": "1002", "username": "fox", "global_name": "FOX", "avatar": null },
                },
                "members": {
                    "1001": { "nick": "Snekky", "avatar": "a_hash" },
                    "1002": { "nick": null, "avatar": "a_hash" },
                },
                "roles": { "50": { "id": "50", "name": "Staff", "color": 0 } },
                "channels": {
                    "20": { "id": "20", "name": "events", "type": 15 },
                    "30": { "id": "30", "name": "Bar meet", "type": 11, "parent_id": "20" },
                },
            })
        );
    }

    #[tokio::test]
    async fn only_organizers_the_event_thread_and_its_forum_and_mentioned_ids_are_resolved() {
        let document = written(&bot(), "no one here <@1004x>").await;
        let resolved = resolved_of(&document);
        assert_eq!(resolved["users"].as_object().unwrap().keys().collect::<Vec<_>>(), ["1001"]);
        assert!(resolved.get("roles").is_none());
        assert_eq!(resolved["channels"].as_object().unwrap().len(), 2);
        let mentioned = written(&bot(), "<@!1004>").await;
        assert!(resolved_of(&mentioned)["users"].get("1004").is_some());
    }

    #[tokio::test]
    async fn a_lookup_that_fails_leaves_the_id_out_and_the_save_goes_on() {
        let text = "<@777> <@&778> <#779>";
        let document = written(&bot(), text).await;
        let resolved = resolved_of(&document);
        assert!(resolved["users"].get("777").is_none() && resolved.get("roles").is_none());
        assert!(resolved["channels"].get("779").is_none());
        assert_eq!(document["components"][0]["content"]["und"], text);
    }

    #[tokio::test]
    async fn a_channel_of_another_server_is_not_resolved() {
        let bot = bot();
        bot.cache.insert_channel(CachedChannel { guild_id: Id::new(2), ..forum(90, "elsewhere", vec![]) });
        let document = written(&bot, "<#90>").await;
        assert!(resolved_of(&document)["channels"].get("90").is_none());
    }

    #[tokio::test]
    async fn an_entry_that_cannot_be_looked_up_again_keeps_what_the_document_already_had() {
        let bot = bot();
        let first = written(&bot, "<@1002>").await;
        let mut again = first.clone();
        again["components"][0]["content"]["und"] = json!("<@1002> <@1005>");
        let mut known = ResolvedObjects::of_component(resolved_of(&first));
        known.users.insert(Id::new(1005), ResolvedUser { id: Id::new(1005), username: "gone".to_owned(), global_name: None, avatar: None });
        let with_gone = crate::event::discord_components::document_with_discord_components(&again, &[Id::new(1001)], "https://discord.com/channels/1/30", known.component(Id::new(GUILD)));
        let rewritten = bot.document_with_discord_objects(&thread("Bar meet"), &[Id::new(1001)], &with_gone).await;
        assert_eq!(resolved_of(&rewritten)["users"]["1005"]["username"], "gone");
    }

    #[tokio::test]
    async fn the_event_document_names_its_organizers_in_order_and_its_post() {
        let bot = bot();
        let organizers = [Id::new(1002), Id::new(1001)];
        let document = bot.document_with_discord_objects(&thread("Bar meet"), &organizers, &described("")).await;
        assert_eq!(organizers_of_document(&document), organizers);
        assert!(document["components"].as_array().unwrap().contains(&json!({
            "$type": "directory.evnt.component.source#0",
            "url": "https://discord.com/channels/1/30",
        })));
        let users: Vec<&String> = resolved_of(&document)["users"].as_object().unwrap().keys().collect();
        assert_eq!(users, ["1001", "1002"]);
    }

    pub fn stored_event(document: &Value) -> EventPost {
        EventPost {
            thread_id: Id::new(THREAD),
            guild_id: Id::new(GUILD),
            forum_id: Id::new(FORUM),
            role_id: Id::new(70),
            attend_reaction: "👋".to_owned(),
            organizers: vec![Id::new(1001)],
            document: document.clone(),
            updated_at: 1_800_000_000,
            link_id: "link-1".to_owned(),
        }
    }

    #[tokio::test]
    async fn the_startup_backfill_fills_a_document_once_and_leaves_a_filled_one_alone() {
        let bot = bot();
        let plain = json!({ "v": "0.2", "id": "urn:uuid:1", "name": { "und": "Bar meet" } });
        bot.db.save_event(&stored_event(&plain)).unwrap();
        bot.add_discord_objects_to_events_lacking_them().await.unwrap();
        let filled = bot.db.event_of_thread(Id::new(THREAD)).unwrap().unwrap();
        let source_url = event_source_url(Id::new(GUILD), Id::new(THREAD));
        assert!(!lacks_discord_components(&filled.document, &filled.organizers, &source_url, Id::new(THREAD)));
        assert_eq!(filled.updated_at, 1_800_000_000);
        bot.members.insert(Id::new(GUILD), member(1001, "renamed", None));
        bot.add_discord_objects_to_events_lacking_them().await.unwrap();
        let again = bot.db.event_of_thread(Id::new(THREAD)).unwrap().unwrap();
        assert_eq!(again.document, filled.document);
    }

    fn member_update(id: u64, username: &str, nick: &str) -> MemberUpdate {
        serde_json::from_value(json!({
            "guild_id": "1", "roles": [], "nick": nick, "avatar": null, "pending": false,
            "user": { "id": id.to_string(), "username": username, "discriminator": "0", "avatar": null, "global_name": "G" },
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn a_member_update_refreshes_every_event_whose_resolved_component_lists_the_user() {
        let bot = bot();
        let mut event = stored_event(&described("<@1002>"));
        event.organizers = vec![Id::new(1001)];
        let document = bot.document_with_discord_objects(&thread("Bar meet"), &event.organizers, &event.document).await;
        bot.db.save_event(&EventPost { document, ..event }).unwrap();
        crate::bot::event_post::update_events_of_member(&bot, &member_update(1002, "newfox", "Foxy")).await.unwrap();
        let stored = bot.db.event_of_thread(Id::new(THREAD)).unwrap().unwrap();
        let resolved = resolved_of(&stored.document);
        assert_eq!(resolved["users"]["1002"]["username"], "newfox");
        assert_eq!(resolved["members"]["1002"]["nick"], "Foxy");
        assert_eq!(resolved["users"]["1001"]["username"], "snek");
        assert_eq!(stored.updated_at, 1_800_000_000);
    }

    #[tokio::test]
    async fn renaming_the_thread_refreshes_its_entry_in_the_document() {
        let bot = bot();
        let document = bot.document_with_discord_objects(&thread("Bar meet"), &[Id::new(1001)], &described("")).await;
        let mut already_named = document.clone();
        already_named["name"] = json!({ "und": "Pub meet" });
        bot.db.save_event(&stored_event(&already_named)).unwrap();
        crate::bot::event_lifecycle::rename_event_of_thread(&bot, &thread("Pub meet")).await.unwrap();
        let stored = bot.db.event_of_thread(Id::new(THREAD)).unwrap().unwrap();
        assert_eq!(resolved_of(&stored.document)["channels"]["30"]["name"], "Pub meet");
    }

    #[tokio::test]
    async fn a_guild_update_refreshes_the_guild_in_every_event_of_that_guild() {
        let bot = bot();
        let document = bot.document_with_discord_objects(&thread("Bar meet"), &[Id::new(1001)], &described("")).await;
        bot.db.save_event(&stored_event(&document)).unwrap();
        let update: GuildUpdate = serde_json::from_value(json!({
            "id": "1", "name": "hajhouse", "icon": null, "owner_id": "100", "afk_timeout": 300, "default_message_notifications": 0,
            "explicit_content_filter": 0, "features": [], "mfa_level": 0, "nsfw_level": 0, "preferred_locale": "en-US", "premium_tier": 0,
            "roles": [], "emojis": [], "system_channel_flags": 0, "verification_level": 0, "stickers": [], "premium_progress_bar_enabled": false,
        }))
        .unwrap();
        crate::bot::event_post::update_events_of_guild(&bot, &update).await.unwrap();
        let stored = bot.db.event_of_thread(Id::new(30)).unwrap().unwrap();
        assert_eq!(resolved_of(&stored.document)["guild"], json!({ "id": "1", "name": "hajhouse", "icon": null }));
        assert_eq!(stored.updated_at, 1_800_000_000);
    }

    fn flavorless(text: &str) -> Value {
        let mut document = described(text);
        document["components"][0].as_object_mut().unwrap().shift_remove("flavor");
        document
    }

    #[tokio::test]
    async fn the_startup_backfill_flavors_a_flavorless_description_that_uses_discord_markup_and_no_other() {
        let backfilled = bot();
        backfilled.db.save_event(&stored_event(&flavorless("Hi <@1002> <:hello:1550491800844636291>"))).unwrap();
        backfilled.add_discord_objects_to_events_lacking_them().await.unwrap();
        let flavored = backfilled.db.event_of_thread(Id::new(THREAD)).unwrap().unwrap();
        assert_eq!(flavored.document["components"][0]["flavor"], "discord");
        assert_eq!(flavored.document["components"][0]["content"]["und"], "Hi <@1002> <:hello:1550491800844636291>");
        assert!(resolved_of(&flavored.document)["users"].get("1002").is_some());
        backfilled.add_discord_objects_to_events_lacking_them().await.unwrap();
        assert_eq!(backfilled.db.event_of_thread(Id::new(THREAD)).unwrap().unwrap().document, flavored.document);
        assert_eq!(flavored.updated_at, 1_800_000_000);

        let plain = bot();
        plain.db.save_event(&stored_event(&flavorless("Bring snacks"))).unwrap();
        plain.add_discord_objects_to_events_lacking_them().await.unwrap();
        let unflavored = plain.db.event_of_thread(Id::new(THREAD)).unwrap().unwrap();
        assert!(unflavored.document["components"][0].get("flavor").is_none());
        assert_eq!(unflavored.document["components"][0]["content"]["und"], "Bring snacks");
    }
}
