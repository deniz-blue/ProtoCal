use twilight_model::{channel::ChannelType, guild::Permissions, id::Id};

use super::{
    config_page::{ConfigPageOptions, config_page},
    edit_return_page::edit_return_page,
    home_page::home_page,
};
use crate::{
    bot::guild_config::ForumConfig,
    config::test_links,
    discord::{
        cache::{CachedChannel, CachedRole},
        fixtures::forum,
    },
};

fn forum_config(forum_id: u64, name: Option<&str>) -> ForumConfig {
    ForumConfig {
        forum_id: Id::new(forum_id),
        name: name.map(str::to_owned),
        is_event_forum: true,
        announce_role_id: None,
        announce_channel_id: None,
        review_channel_id: None,
        staff_skip_review: true,
        has_default_reaction: true,
        everyone_can_view: true,
        everyone_can_post: false,
        link_id: Some(format!("forum-{forum_id}")),
    }
}

fn role(id: u64, name: &str) -> CachedRole {
    CachedRole { id: Id::new(id), name: name.to_owned(), permissions: Permissions::empty(), position: 0, managed: false, color: 0 }
}

fn text_channel(id: u64, name: &str) -> CachedChannel {
    CachedChannel { kind: ChannelType::GuildText, ..forum(id, name, vec![]) }
}

#[test]
fn config_page_matches_its_reference() {
    let forums = [
        ForumConfig {
            announce_role_id: Some("51".to_owned()),
            announce_channel_id: Some("30".to_owned()),
            review_channel_id: Some("31".to_owned()),
            staff_skip_review: false,
            everyone_can_post: true,
            ..forum_config(20, Some("meets"))
        },
        ForumConfig {
            is_event_forum: false,
            link_id: None,
            everyone_can_view: false,
            has_default_reaction: false,
            ..forum_config(21, Some("hidden <one>"))
        },
        ForumConfig { has_default_reaction: false, ..forum_config(22, Some("no reaction")) },
        ForumConfig {
            everyone_can_view: false,
            has_default_reaction: false,
            review_channel_id: Some("30".to_owned()),
            ..forum_config(23, None)
        },
    ];
    let roles = [role(51, "Pings & <news>"), role(52, "Member")];
    let text_channels = [text_channel(30, "review"), text_channel(31, "mod's \"desk\"")];
    let options = ConfigPageOptions {
        guild_name: "haj & <house>",
        forums: &forums,
        roles: &roles,
        text_channels: &text_channels,
        saved: false,
    };
    assert_eq!(config_page(&test_links(), &options), include_str!("reference/config_page_forums.html"));
}

#[test]
fn empty_config_page_matches_its_reference() {
    let options = ConfigPageOptions { guild_name: "empty", forums: &[], roles: &[], text_channels: &[], saved: true };
    assert_eq!(config_page(&test_links(), &options), include_str!("reference/config_page_empty.html"));
}

#[test]
fn edit_return_page_matches_its_reference() {
    assert_eq!(edit_return_page(), include_str!("reference/edit_return_page.html"));
}

#[test]
fn saved_config_page_shows_the_save_button_as_saved() {
    let forums = [forum_config(20, Some("meets"))];
    let options = ConfigPageOptions { guild_name: "g", forums: &forums, roles: &[], text_channels: &[], saved: true };
    assert!(config_page(&test_links(), &options).contains("<form method=\"post\" class=\"saved\">"));
}

#[test]
fn config_page_without_roles_has_no_announce_role_picker() {
    let forums = [forum_config(20, Some("meets"))];
    let options = ConfigPageOptions { guild_name: "g", forums: &forums, roles: &[], text_channels: &[], saved: false };
    assert!(!config_page(&test_links(), &options).contains("Announce role"));
}

#[test]
fn staff_skip_review_row_is_checked_only_when_the_forum_skips_review_for_staff() {
    let forums = [
        forum_config(20, Some("skips")),
        ForumConfig { staff_skip_review: false, ..forum_config(21, Some("reviews staff")) },
    ];
    let options = ConfigPageOptions { guild_name: "g", forums: &forums, roles: &[], text_channels: &[], saved: false };
    let page = config_page(&test_links(), &options);
    assert!(page.contains("name=\"staff-skip-review\" value=\"20\" checked />"));
    assert!(page.contains("name=\"staff-skip-review\" value=\"21\" />"));
}

#[test]
fn home_page_invites_the_bot_with_its_application_id() {
    let page = home_page(Id::new(42));
    assert!(page.contains(
        "href=\"https://discord.com/oauth2/authorize?client_id=42&amp;scope=bot+applications.commands&amp;permissions="
    ));
}
