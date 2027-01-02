//! The commands that put the player somewhere else.

use crate::model::{GameMode, PlayerCommand, WorldInfo};
use crate::protocol::generated::play::clientbound::{Respawn, SetCamera};
use crate::protocol::{Uuid, VarInt, marker};

use super::Control;
use crate::edge::states::menu::closed;
use crate::edge::states::world;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

/// A dimension name that stands for no world.
const BETWEEN: &str = "orewyn:between";

impl Control {
    /// Takes the client out of its level: it keeps the level of a respawn
    /// whose dimension name it has, with the dimension type that it built the
    /// level with.
    pub(super) async fn leave_level(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        to: &WorldInfo,
    ) -> Result<(), EdgeError> {
        let mut spawn = world::spawn_info(ctx, to, self.last_death.as_ref())?;
        spawn.dimension = world::identifier(BETWEEN)?;
        io.send(&Respawn {
            spawn,
            data_to_keep: 0,
        })
        .await
    }

    /// Puts the client in a world. In its own level it keeps its entities.
    pub(super) async fn respawn(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        to: &WorldInfo,
        new_level: bool,
    ) -> Result<(), EdgeError> {
        // A client that was moved to another world without a respawn still calls
        // it by the old name. A respawn to that name would keep what it shows.
        if new_level && self.place.label != self.place.world && to.id == self.place.label {
            self.others.remove_shown(io, &mut self.board).await?;
            self.chunks.forget_all(io).await?;
        }
        self.chunks.clear();
        self.place.world.clone_from(&to.id);
        self.place.label.clone_from(&to.id);
        ctx.dimension_type(&to.id).clone_into(&mut self.place.kind);
        self.place.at = None;
        if new_level {
            self.chunks.fakes.clear();
            self.others.forget_npcs(io, &mut self.board).await?;
            self.others.respawned();
        }
        if let Some(menu) = self.menu.forget() {
            closed(ctx, player, menu);
        }
        self.screens.forget();
        self.dialog.forget();
        let died = self.last_death.as_ref();
        world::respawn(io, ctx, to, died, &mut self.teleports).await?;
        self.screens.resend_own(io).await?;
        self.environment.respawned(io, new_level).await?;
        // The respawn packet makes the client a spectator again.
        if self.mode != GameMode::Spectator {
            self.game_mode(io, player, self.mode, self.abilities)
                .await?;
        }
        // Vanilla sends the level again after each respawn.
        self.tell_operator_level(io).await
    }

    /// Shows a world with no respawn: its chunks and entities take the place of the old
    /// ones, and the client keeps its level and the name of it. The teleport follows.
    /// Only a respawn changes the dimension type, with its sky and height.
    pub(super) async fn move_seamlessly(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        to: &WorldInfo,
    ) -> Result<(), EdgeError> {
        if ctx.dimension_type(&to.id) != self.place.kind {
            return self.respawn(io, ctx, player, to, true).await;
        }
        self.others.remove_shown(io, &mut self.board).await?;
        self.chunks.forget_all(io).await?;
        self.chunks.clear();
        self.chunks.fakes.clear();
        self.place.world.clone_from(&to.id);
        self.place.at = None;
        self.environment.left(io).await?;
        // The camera may have followed an entity that is gone now.
        let camera_id = VarInt(self.entity_id);
        io.send(&SetCamera { camera_id }).await?;
        world::default_spawn(io, to, &self.place.label).await
    }

    /// A setback or a revival: moves from before it count only once the client confirms.
    pub(super) async fn put(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Teleport { position, rotation } => {
                self.ordered += 1;
                self.teleport(io, position, rotation).await
            }
            PlayerCommand::Revive { world, new_level } => {
                self.respawn(io, ctx, player, &world, new_level).await?;
                self.ordered += 1;
                self.awaiting = Some(self.teleports);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
