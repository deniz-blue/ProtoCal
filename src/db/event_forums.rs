use rusqlite::{OptionalExtension as _, Row, params};
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker},
};

use super::{Database, parsed, parsed_optional};
use crate::records::EventForum;

const COLUMNS: &str = "forum_id, guild_id, announce_role_id, review_channel_id, link_id, announce_channel_id, staff_skip_review";

fn event_forum_of_row(row: &Row) -> rusqlite::Result<EventForum> {
    Ok(EventForum {
        forum_id: parsed(row, 0)?,
        guild_id: parsed(row, 1)?,
        announce_role_id: parsed_optional(row, 2)?,
        review_channel_id: parsed_optional(row, 3)?,
        link_id: row.get(4)?,
        announce_channel_id: parsed_optional(row, 5)?,
        staff_skip_review: row.get(6)?,
    })
}

impl Database {
    pub fn event_forum_of(&self, forum_id: Id<ChannelMarker>) -> anyhow::Result<Option<EventForum>> {
        self.with(|db| {
            db.query_row(
                &format!("SELECT {COLUMNS} FROM event_forums WHERE forum_id = ?1"),
                [forum_id.to_string()],
                event_forum_of_row,
            )
            .optional()
        })
    }

    pub fn event_forum_of_link_id(&self, link_id: &str) -> anyhow::Result<Option<EventForum>> {
        self.with(|db| {
            db.query_row(
                &format!("SELECT {COLUMNS} FROM event_forums WHERE link_id = ?1"),
                [link_id],
                event_forum_of_row,
            )
            .optional()
        })
    }

    pub fn event_forums_of_guild(&self, guild_id: Id<GuildMarker>) -> anyhow::Result<Vec<EventForum>> {
        self.with(|db| {
            db.prepare(&format!("SELECT {COLUMNS} FROM event_forums WHERE guild_id = ?1"))?
                .query_map([guild_id.to_string()], event_forum_of_row)?
                .collect()
        })
    }

    pub fn save_event_forum(&self, forum: &EventForum) -> anyhow::Result<()> {
        self.with(|db| {
            db.execute(
                &format!(
                    "INSERT INTO event_forums ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT (forum_id) DO UPDATE SET guild_id = excluded.guild_id,
                     announce_role_id = excluded.announce_role_id, review_channel_id = excluded.review_channel_id,
                     announce_channel_id = excluded.announce_channel_id, staff_skip_review = excluded.staff_skip_review"
                ),
                params![
                    forum.forum_id.to_string(),
                    forum.guild_id.to_string(),
                    forum.announce_role_id.map(|id| id.to_string()),
                    forum.review_channel_id.map(|id| id.to_string()),
                    forum.link_id,
                    forum.announce_channel_id.map(|id| id.to_string()),
                    forum.staff_skip_review,
                ],
            )
            .map(drop)
        })
    }

    pub fn forget_event_forum(&self, forum_id: Id<ChannelMarker>) -> anyhow::Result<bool> {
        self.with(|db| {
            db.execute("DELETE FROM event_forums WHERE forum_id = ?1", [forum_id.to_string()])
                .map(|deleted| deleted > 0)
        })
    }
}
