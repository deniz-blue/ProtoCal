use std::{
    collections::HashMap,
    sync::{RwLock, RwLockReadGuard, RwLockWriteGuard},
};

use twilight_gateway::Event;
use twilight_model::{
    gateway::payload::incoming::{GuildCreate, MemberUpdate},
    guild::Member,
    id::{
        Id,
        marker::{GuildMarker, UserMarker},
    },
    user::User,
};

use crate::event::resolved_objects::{ResolvedMember, ResolvedUser};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedMember {
    pub user: ResolvedUser,
    pub member: ResolvedMember,
}

pub fn resolved_user_of(user: &User) -> ResolvedUser {
    ResolvedUser {
        id: user.id,
        username: user.name.clone(),
        global_name: user.global_name.clone(),
        avatar: user.avatar.map(|hash| hash.to_string()),
    }
}

impl CachedMember {
    pub fn of(member: &Member) -> Self {
        Self {
            user: resolved_user_of(&member.user),
            member: ResolvedMember { nick: member.nick.clone(), avatar: member.avatar.map(|hash| hash.to_string()) },
        }
    }

    pub fn of_update(update: &MemberUpdate) -> Self {
        Self {
            user: resolved_user_of(&update.user),
            member: ResolvedMember { nick: update.nick.clone(), avatar: update.avatar.map(|hash| hash.to_string()) },
        }
    }
}

type MemberKey = (Id<GuildMarker>, Id<UserMarker>);

#[derive(Default)]
pub struct MemberCache {
    known: RwLock<HashMap<MemberKey, CachedMember>>,
}

impl MemberCache {
    pub fn observe(&self, event: &Event) {
        match event {
            Event::GuildCreate(guild) => {
                if let GuildCreate::Available(guild) = guild.as_ref() {
                    for member in &guild.members {
                        self.insert(guild.id, CachedMember::of(member));
                    }
                }
            }
            Event::MemberAdd(added) => self.insert(added.guild_id, CachedMember::of(&added.member)),
            Event::MemberUpdate(update) => self.insert(update.guild_id, CachedMember::of_update(update)),
            Event::MemberChunk(chunk) => {
                for member in &chunk.members {
                    self.insert(chunk.guild_id, CachedMember::of(member));
                }
            }
            Event::MemberRemove(removed) => {
                self.get_known_mut().remove(&(removed.guild_id, removed.user.id));
            }
            Event::GuildDelete(guild) => self.get_known_mut().retain(|(guild_id, _), _| *guild_id != guild.id),
            _ => {}
        }
    }

    pub fn insert(&self, guild_id: Id<GuildMarker>, member: CachedMember) {
        self.get_known_mut().insert((guild_id, member.user.id), member);
    }

    pub fn get(&self, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> Option<CachedMember> {
        self.get_known().get(&(guild_id, user_id)).cloned()
    }

    fn get_known(&self) -> RwLockReadGuard<'_, HashMap<MemberKey, CachedMember>> {
        self.known.read().expect("member cache lock poisoned")
    }

    fn get_known_mut(&self) -> RwLockWriteGuard<'_, HashMap<MemberKey, CachedMember>> {
        self.known.write().expect("member cache lock poisoned")
    }
}
