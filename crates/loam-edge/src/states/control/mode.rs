//! Game mode and abilities changes of a client in play.

use loam_model::{Abilities, GameMode};
use loam_protocol::generated::play::clientbound::{GameEvent, PlayerAbilities, PlayerInfoUpdate};
use loam_protocol::generated::types::{PlayerAbilityFlags, PlayerInfoEntry};
use loam_protocol::{Masked, MaskedVec, Uuid, marker};

use super::{CHANGE_GAME_MODE, Control};
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::world;

impl Control {
    pub(super) async fn game_mode(
        &mut self,
        io: &mut Io<marker::Play>,
        player: Uuid,
        mode: GameMode,
        abilities: Abilities,
    ) -> Result<(), EdgeError> {
        self.mode = mode;
        let param = match mode {
            GameMode::Survival => 0.0,
            GameMode::Creative => 1.0,
            GameMode::Adventure => 2.0,
            GameMode::Spectator => 3.0,
        };
        let game_type = world::game_type(mode);
        io.send(&GameEvent {
            event: CHANGE_GAME_MODE,
            param,
        })
        .await?;
        let entry = PlayerInfoEntry {
            profile_id: player,
            add_player: None,
            chat_session: None,
            game_mode: Some(game_type),
            listed: None,
            latency: None,
            display_name: None,
            list_order: None,
            show_hat: None,
        };
        let entries = MaskedVec::new(entry.mask(), vec![entry])
            .ok_or_else(|| EdgeError::Setup("tab list entry".into()))?;
        io.send(&PlayerInfoUpdate { entries }).await?;
        self.set_abilities(io, abilities).await
    }

    pub(super) async fn set_abilities(
        &mut self,
        io: &mut Io<marker::Play>,
        a: Abilities,
    ) -> Result<(), EdgeError> {
        self.abilities = a;
        io.send(&PlayerAbilities {
            flags: PlayerAbilityFlags {
                invulnerable: a.invulnerable,
                flying: a.flying,
                can_fly: a.may_fly,
                instabuild: a.instabuild,
            },
            flying_speed: a.fly_speed,
            walking_speed: a.walk_speed,
        })
        .await
    }
}
