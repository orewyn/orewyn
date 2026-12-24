//! The tab list entry of a player.

use crate::model::TabListing;
use crate::protocol::generated::play::clientbound::PlayerInfoUpdate;
use crate::protocol::generated::types::{PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, VarInt, marker};

use super::{Others, game_type};
use crate::edge::states::world::component;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

impl Others {
    pub(super) async fn list(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        shown: TabListing,
    ) -> Result<(), EdgeError> {
        let uuid = shown.uuid;
        let new = !self.listed.contains(&uuid);
        let add_player = if new {
            // A player that left again has no profile to add.
            let Some(member) = ctx.roster.get(uuid) else {
                return Ok(());
            };
            let wire = crate::edge::states::login::wire_profile(&member.profile);
            Some(PlayerInfoAdd {
                name: wire.name,
                properties: wire.properties,
            })
        } else {
            None
        };
        let name = shown.name.as_ref().map(component).transpose()?;
        // A new entry has no name of its own and order 0 without these fields.
        let display_name = (!new || name.is_some()).then_some(name);
        let list_order = (!new || shown.order != 0).then_some(VarInt(shown.order));
        let entry = PlayerInfoEntry {
            profile_id: uuid,
            listed: Some(shown.listed),
            add_player,
            chat_session: None,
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
