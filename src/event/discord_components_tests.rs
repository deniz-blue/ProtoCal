use serde_json::{Value, json};
use twilight_model::id::Id;

use super::{
    discord_components::{
        document_with_discord_components, document_with_refreshed_guild, document_with_refreshed_member, event_source_url, lacks_discord_components,
        organizers_of_document,
    },
    resolved_objects::{ReferencedIds, ResolvedGuild, ResolvedMember, ResolvedObjects, ResolvedUser},
};

const DESCRIPTION: &str = "directory.evnt.text.markdown#0";
const LINK: &str = "directory.evnt.component.link#0";

fn source_url() -> String {
    event_source_url(Id::new(1), Id::new(30))
}

fn user(id: u64, username: &str) -> ResolvedUser {
    ResolvedUser { id: Id::new(id), username: username.to_owned(), global_name: None, avatar: None }
}

fn resolved_with(users: &[ResolvedUser]) -> Value {
    let mut resolved = ResolvedObjects::default();
    for user in users {
        resolved.users.insert(user.id, user.clone());
        resolved.members.insert(user.id, ResolvedMember { nick: None, avatar: None });
    }
    resolved.component(Id::new(1)).unwrap()
}

fn guild(name: &str) -> ResolvedGuild {
    ResolvedGuild { id: Id::new(1), name: name.to_owned(), icon: None }
}

fn base() -> Value {
    json!({
        "v": "0.2",
        "id": "urn:uuid:1",
        "name": { "und": "Bar meet" },
        "components": [
            { "$type": LINK, "url": "https://example.com" },
            { "$type": DESCRIPTION, "flavor": "discord", "content": { "und": "Hi" } },
        ],
    })
}

fn types_of(document: &Value) -> Vec<&str> {
    document["components"].as_array().unwrap().iter().map(|component| component["$type"].as_str().unwrap()).collect()
}

fn organizers() -> Vec<Id<twilight_model::id::marker::UserMarker>> {
    vec![Id::new(1003), Id::new(1001), Id::new(1002)]
}

#[test]
fn every_organizer_gets_a_component_in_the_order_of_the_database_after_the_description_and_the_resolved_component() {
    let resolved = resolved_with(&[user(1001, "a")]);
    let document = document_with_discord_components(&base(), &organizers(), &source_url(), Some(resolved));
    assert_eq!(
        types_of(&document),
        [
            LINK,
            DESCRIPTION,
            "lt.tsx.protocal.discord.resolved#0",
            "lt.tsx.protocal.organizer#0",
            "lt.tsx.protocal.organizer#0",
            "lt.tsx.protocal.organizer#0",
            "directory.evnt.component.source#0",
        ]
    );
    assert_eq!(document["components"][3], json!({ "$type": "lt.tsx.protocal.organizer#0", "user_id": "1003" }));
    assert_eq!(organizers_of_document(&document), organizers());
}

#[test]
fn organizer_and_source_components_from_an_app_are_replaced_not_added_to() {
    let from_an_app = document_with_discord_components(&base(), &[Id::new(9)], "https://discord.com/channels/1/99", None);
    let mut with_other_source = from_an_app.clone();
    with_other_source["components"].as_array_mut().unwrap().push(json!({ "$type": "directory.evnt.component.source#0", "url": "https://example.com/original" }));
    let document = document_with_discord_components(&with_other_source, &organizers(), &source_url(), None);
    let sources: Vec<&Value> = document["components"].as_array().unwrap().iter().filter(|component| component["$type"] == "directory.evnt.component.source#0").collect();
    assert_eq!(sources.len(), 2);
    assert!(sources.contains(&&json!({ "$type": "directory.evnt.component.source#0", "url": source_url() })));
    assert!(sources.contains(&&json!({ "$type": "directory.evnt.component.source#0", "url": "https://example.com/original" })));
    assert_eq!(organizers_of_document(&document), organizers());
}

#[test]
fn writing_the_components_twice_changes_nothing_and_a_written_document_lacks_nothing() {
    let resolved = resolved_with(&[user(1001, "a")]);
    let once = document_with_discord_components(&base(), &organizers(), &source_url(), Some(resolved.clone()));
    let twice = document_with_discord_components(&once, &organizers(), &source_url(), Some(resolved));
    assert_eq!(once, twice);
    assert!(lacks_discord_components(&base(), &organizers(), &source_url(), Id::new(30)));
    let mut with_thread = ResolvedObjects { guild: Some(guild("haj house")), ..Default::default() };
    with_thread.channels.insert(
        Id::new(30),
        crate::event::resolved_objects::ResolvedChannel { id: Id::new(30), name: "bar".to_owned(), kind: 11, parent_id: Some(Id::new(20)) },
    );
    let done = document_with_discord_components(&base(), &organizers(), &source_url(), with_thread.component(Id::new(1)));
    assert!(!lacks_discord_components(&done, &organizers(), &source_url(), Id::new(30)));
    assert!(lacks_discord_components(&done, &[Id::new(1001)], &source_url(), Id::new(30)));
}

#[test]
fn a_member_update_rewrites_only_a_user_the_resolved_component_lists() {
    let document = document_with_discord_components(&base(), &organizers(), &source_url(), Some(resolved_with(&[user(1001, "old")])));
    let member = ResolvedMember { nick: Some("Snek".to_owned()), avatar: Some("abc".to_owned()) };
    let refreshed = document_with_refreshed_member(&document, &user(1001, "new"), &member).unwrap();
    assert_eq!(refreshed["components"][2]["users"]["1001"]["username"], "new");
    assert_eq!(refreshed["components"][2]["members"]["1001"], json!({ "nick": "Snek", "avatar": "abc" }));
    assert_eq!(document_with_refreshed_member(&refreshed, &user(1001, "new"), &member), None);
    assert_eq!(document_with_refreshed_member(&document, &user(5, "x"), &member), None);
}

#[test]
fn ids_are_read_from_every_kind_of_mention() {
    let ids = ReferencedIds::mentioned_in("<@1> <@!2> <@&3> <#4> <@&3> <@x> <#> @5 <@99999999999999999999999>");
    assert_eq!(ids.users.iter().map(ToString::to_string).collect::<Vec<_>>(), ["1", "2"]);
    assert_eq!(ids.roles.len(), 1);
    assert_eq!(ids.channels.len(), 1);
}

#[test]
fn a_guild_update_rewrites_the_guild_of_the_resolved_component_only_when_it_differs() {
    let mut resolved = ResolvedObjects { guild: Some(guild("haj house")), ..Default::default() };
    resolved.users.insert(Id::new(1001), user(1001, "a"));
    let document = document_with_discord_components(&base(), &organizers(), &source_url(), resolved.component(Id::new(1)));
    assert_eq!(document["components"][2]["guild_id"], "1");
    assert_eq!(document["components"][2]["guild"], json!({ "id": "1", "name": "haj house", "icon": null }));
    assert_eq!(document_with_refreshed_guild(&document, &guild("haj house")), None);
    let renamed = ResolvedGuild { icon: Some("hash".to_owned()), ..guild("hajhouse") };
    let refreshed = document_with_refreshed_guild(&document, &renamed).unwrap();
    assert_eq!(refreshed["components"][2]["guild"], json!({ "id": "1", "name": "hajhouse", "icon": "hash" }));
    assert_eq!(document_with_refreshed_guild(&base(), &renamed), None);
}
