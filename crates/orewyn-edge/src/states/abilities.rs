//! The game mode and abilities that a client is told.

use orewyn_model::{Abilities, GameMode};
use orewyn_protocol::generated::play::clientbound::{GameEvent, PlayerAbilities, PlayerInfoUpdate};
use orewyn_protocol::generated::types::{PlayerAbilityFlags, PlayerInfoEntry};
use orewyn_protocol::{Masked, MaskedVec, Uuid, marker};

use crate::error::EdgeError;
use crate::io::Io;
use crate::states::control::Control;
use crate::states::others::game_type;

/// Game event: the client's game mode changes to the parameter.
const CHANGE_GAME_MODE: u8 = 3;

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
        io.send(&GameEvent {
            event: CHANGE_GAME_MODE,
            param,
        })
        .await?;
        let entry = PlayerInfoEntry {
            profile_id: player,
            add_player: None,
            chat_session: None,
            game_mode: Some(game_type(mode)),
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
