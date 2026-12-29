//! The tab list entry of a player.

use crate::model::{ListedPlayer, TabListing};
use crate::net::auth::session::{Profile, ProfileProperty};
use crate::protocol::generated::play::clientbound::{PlayerInfoRemove, PlayerInfoUpdate};
use crate::protocol::generated::types::{PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, PrefixedVec, Uuid, VarInt, marker};

use super::{Others, game_type};
use crate::edge::states::world::component;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

impl Others {
    /// An entry that the kernel lists.
    pub(super) async fn list(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        shown: TabListing,
    ) -> Result<(), EdgeError> {
        self.elsewhere.remove(&shown.uuid);
        let add_player = if self.listed.contains(&shown.uuid) {
            None
        } else {
            // A player that left again has no profile to add.
            let Some(member) = ctx.roster.get(shown.uuid) else {
                return Ok(());
            };
            let wire = crate::edge::states::login::wire_profile(&member.profile);
            Some(PlayerInfoAdd {
                name: wire.name,
                properties: wire.properties,
            })
        };
        self.put(io, ctx, shown, add_player).await
    }

    /// The kernel no longer lists `uuid`. One who went to another game instance stays.
    pub(super) async fn unlist(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        uuid: Uuid,
    ) -> Result<(), EdgeError> {
        let elsewhere = ctx.game.as_deref();
        let elsewhere = elsewhere.and_then(|own| ctx.shared.directory.find_elsewhere(own, uuid));
        match elsewhere {
            Some(player) if self.listed.contains(&uuid) => {
                self.put_elsewhere(io, ctx, player).await
            }
            _ => self.remove(io, uuid).await,
        }
    }

    /// Brings the entries of the players on the proxy's other game instances up to date.
    /// The kernel's own entries win over them.
    pub(crate) async fn merge(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        viewer: Uuid,
    ) -> Result<(), EdgeError> {
        let Some(own) = ctx.game.as_deref() else {
            return Ok(());
        };
        // ponytail: each change is compared with the whole list for each connection.
        // Upgrade path: the directory says what changed.
        let now = ctx.shared.directory.elsewhere(own);
        let gone: Vec<Uuid> = self.elsewhere.keys().copied().collect();
        for uuid in gone.into_iter().filter(|uuid| !now.contains_key(uuid)) {
            self.remove(io, uuid).await?;
        }
        for (uuid, player) in now {
            let kernels = self.listed.contains(&uuid) && !self.elsewhere.contains_key(&uuid);
            if uuid != viewer && !kernels && self.elsewhere.get(&uuid) != Some(&player.entry) {
                self.put_elsewhere(io, ctx, player).await?;
            }
        }
        Ok(())
    }

    async fn put_elsewhere(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: ListedPlayer,
    ) -> Result<(), EdgeError> {
        let uuid = player.entry.uuid;
        let add_player = if self.listed.contains(&uuid) {
            None
        } else {
            let wire = crate::edge::states::login::wire_profile(&Profile {
                id: uuid,
                name: player.name,
                properties: player
                    .properties
                    .into_iter()
                    .map(|(name, value, signature)| ProfileProperty {
                        name,
                        value,
                        signature,
                    })
                    .collect(),
            });
            Some(PlayerInfoAdd {
                name: wire.name,
                properties: wire.properties,
            })
        };
        self.elsewhere.insert(uuid, player.entry.clone());
        self.put(io, ctx, player.entry, add_player).await
    }

    async fn remove(&mut self, io: &mut Io<marker::Play>, uuid: Uuid) -> Result<(), EdgeError> {
        self.elsewhere.remove(&uuid);
        self.sessions.remove(&uuid);
        if self.listed.remove(&uuid) {
            let profile_ids = PrefixedVec::new(vec![uuid])
                .map_err(|_| EdgeError::Setup("tab list removal".into()))?;
            io.send(&PlayerInfoRemove { profile_ids }).await?;
        }
        Ok(())
    }

    /// Tells the client the chat sessions of listed players that it does not
    /// have yet.
    pub(crate) async fn tell_sessions(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
    ) -> Result<(), EdgeError> {
        for (uuid, session) in ctx.roster.chat_sessions() {
            if !self.listed.contains(&uuid) || self.sessions.get(&uuid) == Some(&session.session_id)
            {
                continue;
            }
            self.sessions.insert(uuid, session.session_id);
            let entry = PlayerInfoEntry {
                profile_id: uuid,
                chat_session: Some(Some(session)),
                add_player: None,
                game_mode: None,
                listed: None,
                latency: None,
                display_name: None,
                list_order: None,
                show_hat: None,
            };
            let entries = MaskedVec::new(entry.mask(), vec![entry])
                .ok_or_else(|| EdgeError::Setup("tab list entry".into()))?;
            io.send(&PlayerInfoUpdate { entries }).await?;
        }
        Ok(())
    }

    /// Whether the client lists `uuid`, which it must to take their message
    /// as theirs.
    pub(crate) fn lists(&self, uuid: Uuid) -> bool {
        self.listed.contains(&uuid)
    }

    /// The chat session that the client has of `uuid`.
    pub(crate) fn session_of(&self, uuid: Uuid) -> Option<Uuid> {
        self.sessions.get(&uuid).copied()
    }

    async fn put(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        shown: TabListing,
        add_player: Option<PlayerInfoAdd>,
    ) -> Result<(), EdgeError> {
        let (uuid, new) = (shown.uuid, add_player.is_some());
        let name = shown.name.as_ref().map(component).transpose()?;
        // A new entry has no name of its own and order 0 without these fields.
        let display_name = (!new || name.is_some()).then_some(name);
        // A new entry comes with the session that it already has.
        let session = ctx.roster.chat_session(uuid).filter(|_| new);
        if let Some(session) = &session {
            self.sessions.insert(uuid, session.session_id);
        }
        let list_order = (!new || shown.order != 0).then_some(VarInt(shown.order));
        let entry = PlayerInfoEntry {
            profile_id: uuid,
            listed: Some(shown.listed),
            add_player,
            chat_session: session.map(Some),
            game_mode: Some(game_type(shown.mode)),
            latency: None,
            display_name,
            list_order,
            show_hat: None,
        };
        let entries = MaskedVec::new(entry.mask(), vec![entry])
            .ok_or_else(|| EdgeError::Setup("tab list entry".into()))?;
        io.send(&PlayerInfoUpdate { entries }).await?;
        self.listed.insert(uuid);
        Ok(())
    }
}
