use super::{
    config_form::{ANNOUNCE_CHANNEL_FIELD_PREFIX, ANNOUNCE_FIELD_PREFIX, EVENT_FIELD, REVIEW_FIELD_PREFIX, STAFF_SKIP_REVIEW_FIELD},
    page::{escaped, page},
};
use crate::{
    bot::guild_config::ForumConfig,
    config::Links,
    discord::cache::{CachedChannel, CachedRole},
};

pub struct ConfigPageOptions<'a> {
    pub guild_name: &'a str,
    pub forums: &'a [ForumConfig],
    pub roles: &'a [CachedRole],
    pub text_channels: &'a [CachedChannel],
    pub saved: bool,
}

const SAVE_BAR: &str = "<div class=\"bar\">
\t<button><span class=\"when-unsaved\">Save</span><span class=\"when-saved\">Saved</span></button>
</div>";

const SAVE_STATE_SCRIPT: &str = "<script>
\tconst form = document.querySelector(\"form\");
\thistory.replaceState(null, \"\", location.pathname);
\tform.addEventListener(\"input\", () => form.classList.remove(\"saved\"));
\tform.addEventListener(\"submit\", () => form.classList.add(\"busy\"));
\taddEventListener(\"pageshow\", () => form.classList.remove(\"busy\"));
</script>";

const fn shown_if(shown: bool, text: &str) -> &str {
    if shown { text } else { "" }
}

fn state_notes(forum: &ForumConfig) -> String {
    let named = forum.name.is_some();
    [(!named, "deleted"), (named && !forum.everyone_can_view, "hidden from @everyone")]
        .into_iter()
        .filter(|(shown, _)| *shown)
        .map(|(_, state)| format!("<span class=\"note\">{state}</span>"))
        .collect()
}

fn warning_row(shown: bool, classes: &str, warning: &str) -> String {
    if !shown {
        return String::new();
    }
    format!("\n\t\t\t<p class=\"row warning{classes}\">{warning}</p>")
}

fn option(value: &str, text: &str, selected: bool) -> String {
    format!("<option value=\"{}\"{}>{}</option>", escaped(value), shown_if(selected, " selected"), escaped(text))
}

fn select_row(label: &str, field: &str, aria_label: &str, unset_text: &str, options: &str) -> String {
    format!(
        "\n\t\t\t<div class=\"row\">\n\t\t\t\t<span>{label}</span>\n\t\t\t\t<select name=\"{}\" aria-label=\"{}\">\
         <option value=\"\">{unset_text}</option>{options}</select>\n\t\t\t</div>",
        escaped(field),
        escaped(aria_label)
    )
}

fn announce_row(forum: &ForumConfig, roles: &[CachedRole], label_name: &str) -> String {
    if roles.is_empty() {
        return String::new();
    }
    let options: String = roles
        .iter()
        .map(|role| {
            let role_id = role.id.to_string();
            let selected = forum.announce_role_id.as_deref() == Some(role_id.as_str());
            option(&role_id, &format!("@{}", role.name), selected)
        })
        .collect();
    let field = format!("{ANNOUNCE_FIELD_PREFIX}{}", forum.forum_id);
    select_row("Announce role", &field, &format!("Announce role for {label_name}"), "None", &options)
}

fn channel_options(channels: &[CachedChannel], selected_id: Option<&str>) -> String {
    channels
        .iter()
        .map(|channel| {
            let channel_id = channel.id.to_string();
            option(&channel_id, &format!("#{}", channel.name), selected_id == Some(channel_id.as_str()))
        })
        .collect()
}

fn announce_channel_row(forum: &ForumConfig, roles: &[CachedRole], channels: &[CachedChannel], label_name: &str) -> String {
    if roles.is_empty() {
        return String::new();
    }
    let options = channel_options(channels, forum.announce_channel_id.as_deref());
    let field = format!("{ANNOUNCE_CHANNEL_FIELD_PREFIX}{}", forum.forum_id);
    select_row("Announce in", &field, &format!("Announce channel for {label_name}"), "The post", &options)
}

fn review_row(forum: &ForumConfig, channels: &[CachedChannel], label_name: &str) -> String {
    let options = channel_options(channels, forum.review_channel_id.as_deref());
    let field = format!("{REVIEW_FIELD_PREFIX}{}", forum.forum_id);
    select_row("Review channel", &field, &format!("Review channel for {label_name}"), "None", &options)
}

fn staff_skip_review_row(forum: &ForumConfig) -> String {
    format!(
        "\n\t\t\t<label class=\"row needs-review\">\n\t\t\t\t<span>Staff skip review</span>\n\t\t\t\t\
         <input class=\"switch\" type=\"checkbox\" role=\"switch\" name=\"{STAFF_SKIP_REVIEW_FIELD}\" value=\"{}\"{} />\n\t\t\t</label>",
        escaped(&forum.forum_id.to_string()),
        shown_if(forum.staff_skip_review, " checked"),
    )
}

fn index_row(links: &Links, forum: &ForumConfig) -> String {
    let Some(link_id) = forum.link_id.as_deref() else {
        return String::new();
    };
    let index_url = links.forum_index_url(link_id);
    format!("\n\t\t\t<a class=\"row\" href=\"{}\">Open Evnt index</a>", escaped(&index_url))
}

fn forum_block(links: &Links, forum: &ForumConfig, options: &ConfigPageOptions) -> String {
    let id = forum.forum_id.to_string();
    let shown_name = forum.name.as_ref().map_or_else(|| id.clone(), |name| format!("#{name}"));
    let label_name = forum.name.as_ref().unwrap_or(&id);
    let details = [
        warning_row(forum.name.is_some() && !forum.has_default_reaction, "", "no default reaction"),
        announce_row(forum, options.roles, label_name),
        announce_channel_row(forum, options.roles, options.text_channels, label_name),
        review_row(forum, options.text_channels, label_name),
        staff_skip_review_row(forum),
        warning_row(forum.everyone_can_post, " needs-review", "@everyone has Create Posts"),
        index_row(links, forum),
    ]
    .concat();
    format!(
        "<section class=\"forum\">
\t<label class=\"row\">
\t\t<span>{}{}</span>
\t\t<input class=\"switch\" type=\"checkbox\" role=\"switch\" name=\"{EVENT_FIELD}\" value=\"{}\"{} />
\t</label>
\t<div class=\"details\">
\t\t<div>{details}
\t\t</div>
\t</div>
</section>
",
        escaped(&shown_name),
        state_notes(forum),
        escaped(&id),
        shown_if(forum.is_event_forum, " checked"),
    )
}

fn settings_form(links: &Links, options: &ConfigPageOptions) -> String {
    let forums: String = options.forums.iter().map(|forum| forum_block(links, forum, options)).collect();
    format!(
        "<form method=\"post\"{}>\n<h2>Event forums</h2>\n{forums}{SAVE_BAR}\n</form>\n{SAVE_STATE_SCRIPT}",
        shown_if(options.saved, " class=\"saved\""),
    )
}

pub fn config_page(links: &Links, options: &ConfigPageOptions) -> String {
    let content = if options.forums.is_empty() {
        "<p class=\"empty\">No forums</p>".to_owned()
    } else {
        settings_form(links, options)
    };
    let body = format!("<h1>{}</h1>\n{content}", escaped(options.guild_name));
    page(&format!("ProtoCal · {}", options.guild_name), &body)
}
