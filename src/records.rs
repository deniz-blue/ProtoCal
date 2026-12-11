use serde_json::Value;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, MessageMarker, RoleMarker, UserMarker},
};

#[derive(Clone, Debug, PartialEq)]
pub struct EventForum {
    pub forum_id: Id<ChannelMarker>,
    pub guild_id: Id<GuildMarker>,
    pub announce_role_id: Option<Id<RoleMarker>>,
    pub announce_channel_id: Option<Id<ChannelMarker>>,
    pub review_channel_id: Option<Id<ChannelMarker>>,
    pub staff_skip_review: bool,
    pub link_id: String,
}

impl EventForum {
    pub const fn is_screened(&self) -> bool {
        self.review_channel_id.is_some()
    }

    pub const fn sends_event_to_review(&self, poster_is_moderator: bool) -> bool {
        self.is_screened() && !(poster_is_moderator && self.staff_skip_review)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EventPost {
    pub thread_id: Id<ChannelMarker>,
    pub guild_id: Id<GuildMarker>,
    pub forum_id: Id<ChannelMarker>,
    pub role_id: Id<RoleMarker>,
    pub attend_reaction: String,
    pub organizers: Vec<Id<UserMarker>>,
    pub document: Value,
    pub updated_at: i64,
    pub link_id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarLink {
    pub user_id: Id<UserMarker>,
    pub token: String,
    pub created_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestState {
    Waiting,
    Declined,
}

impl RequestState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Declined => "declined",
        }
    }

    pub fn of_str(text: &str) -> Option<Self> {
        match text {
            "waiting" => Some(Self::Waiting),
            "declined" => Some(Self::Declined),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageAt {
    pub channel_id: Id<ChannelMarker>,
    pub message_id: Id<MessageMarker>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EventRequest {
    pub id: String,
    pub guild_id: Id<GuildMarker>,
    pub forum_id: Id<ChannelMarker>,
    pub host_id: Id<UserMarker>,
    pub document: Value,
    pub state: RequestState,
    pub handled_by: Option<Id<UserMarker>>,
    pub decline_reason: Option<String>,
    pub host_edited: bool,
    pub moderators_edited: bool,
    pub card_channel_id: Id<ChannelMarker>,
    pub card_message_id: Option<Id<MessageMarker>>,
    pub host_dm: Option<MessageAt>,
    pub updated_at: i64,
}

#[cfg(test)]
mod tests {
    use twilight_model::id::Id;

    use super::EventForum;

    fn forum(review_channel: Option<u64>, staff_skip_review: bool) -> EventForum {
        EventForum {
            forum_id: Id::new(2),
            guild_id: Id::new(1),
            announce_role_id: None,
            announce_channel_id: None,
            review_channel_id: review_channel.map(Id::new),
            staff_skip_review,
            link_id: "forum-2".to_owned(),
        }
    }

    #[test]
    fn staff_skip_review_when_the_forum_says_so_and_everyone_else_goes_to_review() {
        let forum = forum(Some(8), true);
        assert!(!forum.sends_event_to_review(true));
        assert!(forum.sends_event_to_review(false));
    }

    #[test]
    fn staff_go_to_review_when_the_forum_does_not_let_them_skip() {
        let forum = forum(Some(8), false);
        assert!(forum.sends_event_to_review(true));
        assert!(forum.sends_event_to_review(false));
    }

    #[test]
    fn a_forum_without_a_review_channel_never_sends_to_review() {
        for staff_skip_review in [true, false] {
            let forum = forum(None, staff_skip_review);
            assert!(!forum.sends_event_to_review(true));
            assert!(!forum.sends_event_to_review(false));
        }
    }
}
