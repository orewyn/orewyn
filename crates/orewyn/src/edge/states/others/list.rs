//! The tab list entry of another player.

use crate::model::GameMode;
use crate::protocol::generated::play::clientbound::PlayerInfoUpdate;
use crate::protocol::generated::types::{PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, Uuid, marker};

use super::{Others, game_type};
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

impl Others {
    pub(super) async fn list(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        uuid: Uuid,
        mode: GameMode,
    ) -> Result<(), EdgeError> {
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
        let entry = PlayerInfoEntry {
            profile_id: uuid,
            listed: new.then_some(true),
            add_player,
            chat_session: None,
            game_mode: Some(game_type(mode)),
            latency: None,
            display_name: None,
            list_order: None,
            show_hat: None,
        };
        let entries = MaskedVec::new(entry.mask(), vec![entry])
            .ok_or_else(|| EdgeError::Setup("tab list entry".into()))?;
        io.send(&PlayerInfoUpdate { entries }).await?;
        self.listed.insert(uuid);
        Ok(())
    }
}
