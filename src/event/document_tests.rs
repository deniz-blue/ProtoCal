use jiff::civil::Date;
use serde_json::{Value, json};
use twilight_model::id::Id;

use super::{
    change_notice::{EventChangeNotice, event_change_notice},
    dates::{event_dates_as_discord, event_is_over_at, event_role_expires_at, event_role_has_expired},
    document::{EventField, EventFieldProblem, new_event_document},
    fields::{EventFields, event_document_of_fields, fields_of_event_document},
    parent::{ParentLink, PartOf, RELATION_TYPE, parent_url_of},
    post::event_post_content,
};

const ID: &str = "http://localhost:8660/events/1.evnt.json";

fn unix(iso: &str) -> i64 {
    iso.parse::<jiff::Timestamp>().unwrap().as_second()
}

#[derive(Default)]
struct Changed<'a> {
    date: Option<&'a str>,
    place: Option<&'a str>,
    description: Option<&'a str>,
}

fn fields(changed: Changed) -> EventFields {
    EventFields {
        name: "Bar meet".to_owned(),
        date: changed.date.map(str::to_owned),
        place: changed.place.map(str::to_owned),
        description: changed.description.map(str::to_owned),
    }
}

fn today() -> Date {
    Date::new(2026, 11, 10).unwrap()
}

fn document_on(changed: Changed, base: &Value) -> Value {
    event_document_of_fields(&fields(changed), base, today()).unwrap()
}

fn document_of(changed: Changed) -> Value {
    document_on(changed, &new_event_document(ID, "Bar meet"))
}

fn problem_of(changed: Changed) -> EventFieldProblem {
    event_document_of_fields(&fields(changed), &new_event_document(ID, "Bar meet"), today()).unwrap_err()
}

#[test]
fn the_form_makes_a_valid_open_evnt_document() {
    let document = document_of(Changed {
        date: Some("2026-12-05 18:00 - 02:00"),
        place: Some("Snekutis, Vilnius"),
        description: Some("Bring snacks"),
    });
    assert_eq!(
        document,
        json!({
            "v": "0.2",
            "id": ID,
            "name": { "und": "Bar meet" },
            "venue": { "address": "Snekutis, Vilnius" },
            "occurrences": [
                { "start": "2026-12-05T18:00[Europe/Vilnius]", "end": "2026-12-06T02:00[Europe/Vilnius]" }
            ],
            "components": [{ "$type": "directory.evnt.text.markdown#0", "flavor": "discord", "content": { "und": "Bring snacks" } }],
        })
    );
}

#[test]
fn dates_that_do_not_exist_or_an_end_before_the_start_are_refused_with_the_field() {
    let date = Some(EventField::Date);
    let impossible = problem_of(Changed { date: Some("2026-02-30"), ..Default::default() });
    assert_eq!(impossible.field, date);
    assert!(impossible.message.starts_with("Date: `2026-02-30` is not a date I can read."));
    assert_eq!(problem_of(Changed { date: Some("someday"), ..Default::default() }).field, date);
    let backwards = problem_of(Changed { date: Some("2026-12-05 18:00 - 2026-12-04 17:00"), ..Default::default() });
    assert_eq!((backwards.field, backwards.message.as_str()), (date, "The start must not be after end."));
}

#[test]
fn the_form_shows_what_the_document_holds_and_saving_it_unchanged_keeps_the_document() {
    let from_an_app = json!({
        "v": "0.2",
        "id": ID,
        "name": { "en": "Bar meet", "lt": "Baro susitikimas" },
        "venue": { "name": { "en": "Snekutis" }, "address": "Stiklių g. 7, Vilnius", "countryCode": "LT" },
        "occurrences": [
            { "start": "2026-12-05T18:00[Europe/Vilnius]" },
            { "start": "2026-12-12T18:00[Europe/Vilnius]" },
        ],
        "components": [{ "$type": "directory.evnt.link#0", "url": "https://example.com" }],
    });
    let shown = fields_of_event_document(&from_an_app);
    assert_eq!(
        shown,
        EventFields {
            name: "Bar meet".to_owned(),
            date: Some("2026-12-05 18:00".to_owned()),
            place: Some("Stiklių g. 7, Vilnius".to_owned()),
            description: None,
        }
    );
    assert_eq!(event_document_of_fields(&shown, &from_an_app, today()).unwrap(), from_an_app);
}

#[test]
fn a_changed_start_keeps_the_other_dates_and_a_changed_place_keeps_the_venue_name() {
    let mut base = document_of(Changed { date: Some("2026-12-05 18:00"), ..Default::default() });
    let mut two_dates = base.clone();
    two_dates["occurrences"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "start": "2026-12-12T18:00[Europe/Vilnius]" }));
    let moved = document_on(Changed { date: Some("2026-12-05 19:00"), ..Default::default() }, &two_dates);
    assert_eq!(
        moved["occurrences"],
        json!([
            { "start": "2026-12-05T19:00[Europe/Vilnius]" },
            { "start": "2026-12-12T18:00[Europe/Vilnius]" },
        ])
    );
    base["venue"] = json!({ "name": { "en": "Snekutis" }, "address": "Stiklių g. 7" });
    let moved_place = Changed { date: Some("2026-12-05 18:00"), place: Some("Totorių g. 1"), ..Default::default() };
    assert_eq!(
        document_on(moved_place, &base)["venue"],
        json!({ "name": { "en": "Snekutis" }, "address": "Totorių g. 1" })
    );
}

#[test]
fn dates_read_in_discord_a_time_a_whole_day_several_days_a_month() {
    let at = unix("2026-12-05T16:00:00Z");
    let evening = document_of(Changed { date: Some("2026-12-05 18:00"), ..Default::default() });
    assert_eq!(event_dates_as_discord(&evening, true), Some(format!("<t:{at}:f> <t:{at}:R>")));
    let until_late = document_of(Changed { date: Some("2026-12-05 18:00 - 2026-12-05 23:00"), ..Default::default() });
    let late = unix("2026-12-05T21:00:00Z");
    assert_eq!(event_dates_as_discord(&until_late, true), Some(format!("<t:{at}:f> – <t:{late}:t> <t:{at}:R>")));
    let weekend = document_of(Changed { date: Some("2026-12-05 - 2026-12-07"), ..Default::default() });
    assert_eq!(
        event_dates_as_discord(&weekend, false).as_deref(),
        Some("Sat, 5 December 2026 – Mon, 7 December 2026")
    );
    let month = document_of(Changed { date: Some("2026-12"), ..Default::default() });
    assert_eq!(event_dates_as_discord(&month, true).as_deref(), Some("December 2026"));
    assert_eq!(event_dates_as_discord(&document_of(Changed::default()), true), None);
}

#[test]
fn an_event_is_over_a_day_after_it_ends_or_after_its_start_when_it_has_no_end() {
    let over = |changed| event_is_over_at(&document_of(changed));
    assert_eq!(over(Changed { date: Some("2026-12-05 18:00"), ..Default::default() }), Some(unix("2026-12-06T16:00:00Z")));
    assert_eq!(over(Changed { date: Some("2026-12-05"), ..Default::default() }), Some(unix("2026-12-06T22:00:00Z")));
    let weekend = Changed { date: Some("2026-12-05 - 2026-12-07"), ..Default::default() };
    assert_eq!(over(weekend), Some(unix("2026-12-08T22:00:00Z")));
    assert_eq!(over(Changed::default()), None);
}

#[test]
fn an_event_role_expires_a_week_after_the_event_ends_and_never_without_a_date() {
    let day_only = document_of(Changed { date: Some("2026-11-15"), ..Default::default() });
    assert_eq!(event_role_expires_at(&day_only), Some(unix("2026-11-22T22:00:00Z")));
    assert!(!event_role_has_expired(&day_only, unix("2026-11-22T21:59:59Z")));
    assert!(event_role_has_expired(&day_only, unix("2026-11-22T22:00:00Z")));
    assert!(!event_role_has_expired(&document_of(Changed::default()), i64::MAX));
}

#[test]
fn a_moved_time_or_place_pings_a_description_change_does_not_no_change_says_nothing() {
    let planned = || Changed { date: Some("2026-12-05 18:00"), place: Some("Bar"), description: Some("Snacks") };
    let before = document_of(planned());
    let moved = Changed { date: Some("2026-12-05 19:00"), place: Some("Park"), ..planned() };
    let notice = event_change_notice(&before, &document_on(moved, &before)).unwrap();
    assert_eq!(
        notice.lines,
        vec![
            format!("📆 ~~<t:{}:f>~~ <t:{}:f>", unix("2026-12-05T16:00:00Z"), unix("2026-12-05T17:00:00Z")),
            "📍 ~~Bar~~ Park".to_owned(),
        ]
    );
    assert!(notice.pings_role);
    let detailed = document_on(Changed { description: Some("More"), ..planned() }, &before);
    assert_eq!(
        event_change_notice(&before, &detailed),
        Some(EventChangeNotice { lines: vec!["-# The details were updated.".to_owned()], pings_role: false })
    );
    assert_eq!(event_change_notice(&before, &before), None);
    let mut cancelled = before.clone();
    cancelled["status"] = json!("cancelled");
    assert_eq!(event_change_notice(&before, &cancelled).unwrap().lines, vec!["❌ **Cancelled**".to_owned()]);
}

const CONVENTION: &str = "https://deniz.blue/events-data/2026/conventions/lituanicon37.evnt.json";

fn with_parent(document: &Value, target: &str) -> Value {
    let mut changed = document.clone();
    let relation = json!({ "$type": RELATION_TYPE, "type": "parent", "target": target });
    match changed.get_mut("components").and_then(Value::as_array_mut) {
        Some(components) => components.push(relation),
        None => changed["components"] = json!([relation]),
    }
    changed
}

#[test]
fn a_parent_from_outside_is_named_on_one_line_no_longer_than_a_thread_name() {
    let long_name = format!("Lituanicon\n\n37 {}", "x".repeat(200));
    let parent = json!({ "v": "0.2", "id": CONVENTION, "name": { "en": long_name } });
    let ParentLink::Outside { name: Some(name), .. } = ParentLink::outside("https://v.test".to_owned(), Some(&parent)) else {
        panic!("the parent has a name");
    };
    assert!(name.starts_with("Lituanicon 37 x"), "{name}");
    assert_eq!(name.chars().count(), 100);
}

#[test]
fn the_post_names_the_parent_event_and_its_dates() {
    let parent = json!({
        "v": "0.2",
        "id": CONVENTION,
        "name": { "en": "Lituanicon 37" },
        "occurrences": [{ "start": "2026-08-15[Europe/Vilnius]", "end": "2026-08-16[Europe/Vilnius]" }],
    });
    let view_url = "https://eventsl.ink/event?url=x".to_owned();
    let part_of = PartOf::of_parent(ParentLink::outside(view_url.clone(), Some(&parent)), Some(&parent));
    let line = part_of.line();
    assert!(line.starts_with("🧩 **Part of:** [Lituanicon 37](<https://eventsl.ink/event?url=x>) · "), "{line}");
    let document = with_parent(&document_of(Changed::default()), CONVENTION);
    assert!(event_post_content(&document, Some(&part_of), &[], None, 0, 2000).contains(&line));

    let unreachable = PartOf::of_parent(ParentLink::outside(view_url, None), None);
    assert_eq!(unreachable.line(), "🧩 **Part of:** [another event](<https://eventsl.ink/event?url=x>)");
    let in_this_server = PartOf::of_parent(ParentLink::Thread(Id::new(42)), None);
    assert_eq!(in_this_server.line(), "🧩 **Part of:** <#42>");
}

#[test]
fn editing_the_form_keeps_the_parent_relation() {
    let with_parent = with_parent(&document_of(Changed { description: Some("Meet at the entrance"), ..Default::default() }), CONVENTION);
    let edited = document_on(Changed { description: Some("Meet at the gate"), ..Default::default() }, &with_parent);
    assert_eq!(parent_url_of(&edited).as_deref(), Some(CONVENTION));
    assert_eq!(
        edited["components"],
        json!([
            { "$type": "directory.evnt.text.markdown#0", "flavor": "discord", "content": { "und": "Meet at the gate" } },
            { "$type": "directory.evnt.component.relation#0", "type": "parent", "target": CONVENTION },
        ])
    );
}

const DISCORD_TEXT: &str = "Hi <:hello:1550491800844636291> <t:1800000000:R> ||spoiler||\n-# small";

fn description_component(document: &Value) -> &Value {
    &document["components"][0]
}

fn app_described_document() -> Value {
    let mut document = new_event_document(ID, "Bar meet");
    document["components"] = json!([{ "$type": "directory.evnt.text.markdown#0", "flavor": "commonmark", "content": { "und": "From the app" } }]);
    document
}

#[test]
fn a_description_written_from_discord_is_flavored_discord_and_kept_byte_for_byte() {
    let document = document_of(Changed { description: Some(DISCORD_TEXT), ..Default::default() });
    assert_eq!(description_component(&document)["flavor"], "discord");
    assert_eq!(description_component(&document)["content"]["und"], DISCORD_TEXT);
}

#[test]
fn an_edited_description_is_flavored_discord_over_the_apps_flavor() {
    let edited = document_on(Changed { description: Some(DISCORD_TEXT), ..Default::default() }, &app_described_document());
    assert_eq!(description_component(&edited)["flavor"], "discord");
    assert_eq!(description_component(&edited)["content"]["und"], DISCORD_TEXT);
}

#[test]
fn a_discord_edit_of_other_fields_leaves_the_description_and_its_flavor_as_stored() {
    let base = app_described_document();
    let mut shown = fields_of_event_document(&base);
    shown.name = "Bar meet 2".to_owned();
    let edited = event_document_of_fields(&shown, &base, today()).unwrap();
    assert_eq!(edited["name"], json!({ "und": "Bar meet 2" }));
    assert_eq!(edited["components"], base["components"]);
}
