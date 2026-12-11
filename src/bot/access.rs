use twilight_model::{
    application::interaction::Interaction,
    channel::ChannelType,
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker},
    },
};

use super::Bot;
use crate::{
    discord::{
        cache::CachedChannel,
        permissions::{MemberRoles, everyone_permissions_in, member_permissions_in},
    },
    records::EventForum,
};

#[derive(Clone, Debug)]
pub struct OpenEventForum {
    pub channel: CachedChannel,
    pub settings: EventForum,
}

pub fn member_roles_of_interaction(interaction: &Interaction) -> Option<MemberRoles> {
    let member = interaction.member.as_ref()?;
    Some(MemberRoles {
        user_id: interaction.author_id()?,
        role_ids: member.roles.clone(),
    })
}

pub fn interaction_has_permission(interaction: &Interaction, permission: Permissions) -> bool {
    interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .is_some_and(|permissions| permissions.contains(permission))
}

impl Bot {
    pub async fn forum_of_guild(&self, guild_id: Id<GuildMarker>, forum_id: Id<ChannelMarker>) -> Option<CachedChannel> {
        self.channel(forum_id)
            .await
            .filter(|forum| forum.guild_id == guild_id && forum.kind == ChannelType::GuildForum)
    }

    pub fn permissions_in(&self, channel: &CachedChannel, member: &MemberRoles) -> Permissions {
        self.cache
            .guild(channel.guild_id)
            .map_or(Permissions::empty(), |guild| member_permissions_in(&guild, channel, member))
    }

    pub fn everyone_permissions_in(&self, channel: &CachedChannel) -> Permissions {
        self.cache
            .guild(channel.guild_id)
            .map_or(Permissions::empty(), |guild| everyone_permissions_in(&guild, channel))
    }

    pub async fn everyone_can_view_forum(&self, guild_id: Id<GuildMarker>, forum_id: Id<ChannelMarker>) -> bool {
        if self.cache.guild(guild_id).is_none() {
            return false;
        }

        self.forum_of_guild(guild_id, forum_id).await.is_some_and(|forum| self.everyone_permissions_in(&forum).contains(Permissions::VIEW_CHANNEL))
    }

    pub fn is_event_moderator(&self, member: &MemberRoles, forum: &CachedChannel) -> bool {
        self.permissions_in(forum, member).contains(Permissions::MANAGE_THREADS)
    }

    pub fn event_goes_to_review(&self, member: &MemberRoles, forum: &OpenEventForum) -> bool {
        forum.settings.sends_event_to_review(self.is_event_moderator(member, &forum.channel))
    }

    fn member_may_post_event_in(&self, member: &MemberRoles, forum: &OpenEventForum) -> bool {
        let needed = if forum.settings.is_screened() {
            Permissions::VIEW_CHANNEL
        } else {
            Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES
        };
        self.permissions_in(&forum.channel, member).contains(needed)
    }

    pub async fn event_forums_open_to(&self, guild_id: Id<GuildMarker>, member: &MemberRoles) -> anyhow::Result<Vec<OpenEventForum>> {
        let mut forums = vec![];
        for settings in self.db.event_forums_of_guild(guild_id)? {
            let Some(channel) = self.forum_of_guild(guild_id, settings.forum_id).await else {
                continue;
            };
            let forum = OpenEventForum { channel, settings };
            if self.member_may_post_event_in(member, &forum) {
                forums.push(forum);
            }
        }
        Ok(forums)
    }

    pub async fn event_forum_open_to(
        &self,
        guild_id: Id<GuildMarker>,
        member: &MemberRoles,
        forum_id: Id<ChannelMarker>,
    ) -> anyhow::Result<Option<OpenEventForum>> {
        let forums = self.event_forums_open_to(guild_id, member).await?;
        Ok(forums.into_iter().find(|forum| forum.channel.id == forum_id))
    }
}

#[cfg(test)]
mod tests {
    use twilight_http::Client;
    use twilight_model::id::Id;

    use super::{Bot, OpenEventForum};
    use crate::{
        config::test_links,
        db::Database,
        discord::{
            fixtures::{GUILD, MEMBER_ROLE, STAFF_ROLE, forum, guild},
            permissions::MemberRoles,
        },
        records::EventForum,
    };

    fn bot() -> Bot {
        let bot = Bot::new(Client::new(String::new()), Id::new(1), Id::new(2), Database::in_memory(), test_links());
        bot.cache.insert_guild(guild());
        bot
    }

    fn open_forum(review_channel: Option<u64>, staff_skip_review: bool) -> OpenEventForum {
        OpenEventForum {
            channel: forum(20, "events", vec![]),
            settings: EventForum {
                forum_id: Id::new(20),
                guild_id: Id::new(GUILD),
                announce_role_id: None,
                announce_channel_id: None,
                review_channel_id: review_channel.map(Id::new),
                staff_skip_review,
                link_id: "forum-20".to_owned(),
            },
        }
    }

    fn member_with(role: u64) -> MemberRoles {
        MemberRoles { user_id: Id::new(7), role_ids: vec![Id::new(role)] }
    }

    #[tokio::test]
    async fn staff_skip_review_by_default_and_members_do_not() {
        let bot = bot();
        let forum = open_forum(Some(30), true);
        assert!(!bot.event_goes_to_review(&member_with(STAFF_ROLE), &forum));
        assert!(bot.event_goes_to_review(&member_with(MEMBER_ROLE), &forum));
    }

    #[tokio::test]
    async fn staff_go_to_review_when_the_forum_turns_skipping_off() {
        let bot = bot();
        let forum = open_forum(Some(30), false);
        assert!(bot.event_goes_to_review(&member_with(STAFF_ROLE), &forum));
        assert!(bot.event_goes_to_review(&member_with(MEMBER_ROLE), &forum));
    }

    #[tokio::test]
    async fn an_unscreened_forum_reviews_nobody_whatever_the_switch_says() {
        let bot = bot();
        for staff_skip_review in [true, false] {
            let forum = open_forum(None, staff_skip_review);
            assert!(!bot.event_goes_to_review(&member_with(STAFF_ROLE), &forum));
            assert!(!bot.event_goes_to_review(&member_with(MEMBER_ROLE), &forum));
        }
    }
}
