use serde_json::{Value, json};

use super::discord_markup::{document_with_discord_flavor_where_certain, uses_discord_only_markup};

fn described(flavor: Option<&str>, text: &str) -> Value {
    let mut description = json!({ "$type": "directory.evnt.text.markdown#0", "content": { "und": text } });
    if let Some(flavor) = flavor {
        description["flavor"] = json!(flavor);
    }
    json!({ "v": "0.2", "id": "urn:uuid:1", "name": { "und": "Bar meet" }, "components": [description] })
}

#[test]
fn each_discord_only_marker_is_recognised() {
    for text in [
        "hi <@123456789012345678>",
        "hi <@!123456789012345678>",
        "<@&123456789012345678> come",
        "see <#123456789012345678>",
        "<:hello:1550491800844636291>",
        "<a:dance:1550491800844636291>",
        "<t:1800000000>",
        "<t:1800000000:R>",
        "</event new:123456789012345678>",
        "</mycalendar:123456789012345678>",
        "a ||spoiler|| b",
        "||two\nlines||",
        "first\n-# small print",
        "-# starts here",
    ] {
        assert!(uses_discord_only_markup(text), "{text:?}");
    }
}

#[test]
fn text_without_discord_only_markup_is_not_taken_for_discord() {
    for text in [
        "Bring snacks",
        "**bold** and [a link](https://example.com) and `code`",
        "a | b || c is not a spoiler",
        "||||",
        "a - # not a subtext, and-# neither",
        "<b>html</b> <https://example.com> <@everyone>",
        "<:x:1> <@abc> <#> <t:soon>",
    ] {
        assert!(!uses_discord_only_markup(text), "{text:?}");
    }
}

#[test]
fn a_flavorless_description_with_such_markup_gets_flavor_discord_once() {
    let document = described(None, "Hi <:hello:1550491800844636291>\nbring ||snacks||");
    let flavored = document_with_discord_flavor_where_certain(&document).unwrap();
    assert_eq!(flavored["components"][0]["flavor"], "discord");
    assert_eq!(flavored["components"][0]["content"], document["components"][0]["content"]);
    assert_eq!(document_with_discord_flavor_where_certain(&flavored), None);
}

#[test]
fn a_plain_flavorless_description_and_one_with_a_flavor_are_left_alone() {
    assert_eq!(document_with_discord_flavor_where_certain(&described(None, "Bring snacks")), None);
    assert_eq!(document_with_discord_flavor_where_certain(&described(Some("commonmark"), "Hi <@123456789012345678>")), None);
    assert_eq!(document_with_discord_flavor_where_certain(&json!({ "v": "0.2", "id": "x", "name": { "und": "y" } })), None);
}
