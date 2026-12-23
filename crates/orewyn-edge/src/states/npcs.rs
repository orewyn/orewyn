//! Showing an NPC: a profile that is not in the tab list, then a player entity
//! ([ADR 0485](../../../../docs/adr/0485-player-npcs.md)).

use orewyn_model::NpcLook;
use orewyn_protocol::generated::play::clientbound::{PlayerInfoRemove, PlayerInfoUpdate};
use orewyn_protocol::generated::types::{PlayerInfoAdd, PlayerInfoEntry, ProfileProperty};
use orewyn_protocol::{BoundedString, Masked, MaskedVec, PrefixedVec, Uuid, marker};

use super::others::Others;
use crate::error::EdgeError;
use crate::io::Io;

fn profile(look: &NpcLook) -> Result<PlayerInfoAdd, EdgeError> {
    let textures = look.skin.iter().map(|s| ProfileProperty {
        name: BoundedString::truncated("textures"),
        value: BoundedString::truncated(&s.value),
        signature: Some(BoundedString::truncated(&s.signature)),
    });
    Ok(PlayerInfoAdd {
        name: BoundedString::truncated(&look.name),
        properties: PrefixedVec::new(textures.collect())
            .map_err(|_| EdgeError::Setup("NPC skin".into()))?,
    })
}

impl Others {
    /// Gives the client the profile of an NPC, which its entity needs.
    pub(super) async fn list_npc(
        &mut self,
        io: &mut Io<marker::Play>,
        uuid: Uuid,
        look: &NpcLook,
    ) -> Result<(), EdgeError> {
        // A client keeps the first profile it got: take an old one away, which a
        // change of world leaves behind.
        self.forget_npc(io, uuid).await?;
        let entry = PlayerInfoEntry {
            profile_id: uuid,
            listed: Some(false),
            add_player: Some(profile(look)?),
            chat_session: None,
            game_mode: None,
            latency: None,
            display_name: None,
            list_order: None,
            show_hat: None,
        };
        let entries = MaskedVec::new(entry.mask(), vec![entry])
            .ok_or_else(|| EdgeError::Setup("NPC profile".into()))?;
        io.send(&PlayerInfoUpdate { entries }).await?;
        self.npcs.insert(uuid);
        Ok(())
    }

    /// Takes the profile of an NPC off the client; does nothing for a player.
    pub(super) async fn forget_npc(
        &mut self,
        io: &mut Io<marker::Play>,
        uuid: Uuid,
    ) -> Result<(), EdgeError> {
        if self.npcs.remove(&uuid) {
            let profile_ids = PrefixedVec::new(vec![uuid])
                .map_err(|_| EdgeError::Setup("NPC profile removal".into()))?;
            io.send(&PlayerInfoRemove { profile_ids }).await?;
        }
        Ok(())
    }
}
