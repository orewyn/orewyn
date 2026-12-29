//! A client that stayed in play reaches the next instance
//! ([ADR-3215](../../../../docs/adr/ADR-3215-seamless-switches.md)). The
//! client is not told to forget anything, so the edge takes away what the
//! instance before showed, and keeps the next one from sending the client to
//! a place where it already is.

use crate::model::{BlockPlace, GameMode, PlayerCommand, WorldInfo};
use crate::protocol::generated::play::clientbound::{
    ClearDialog, ContainerClose, PlayerPosition, RemoveMobEffect, SetCamera, SetChunkCacheRadius,
    SetSimulationDistance,
};
use crate::protocol::generated::types::{PositionMoveRotation, Vec3d};
use crate::protocol::{Uuid, VarInt, marker};

use super::Control;
use crate::edge::states::handover::Handover;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

/// Every part of a position is relative to the client's own: zeros leave it
/// where it is and moving as it is.
const STAY: i32 = 0xff;
/// The velocity alone is relative: the client keeps moving.
const KEEP_VELOCITY: i32 = 0xe0;
/// How far the saved position may be from where the client says it is for
/// the client to keep its own: what it walks while the instances hand it on.
const NEAR: f64 = 3.0;
/// No teleport has this ID: the client's moves are dropped until the next
/// instance has placed it.
const UNPLACED: i32 = 0;

/// Where the client is.
#[derive(Debug, Default)]
pub(crate) struct Place {
    /// The world that the player is in.
    pub(in crate::states) world: String,
    /// The name that the client has for it: a move can change the world and
    /// not the name.
    pub(in crate::states) label: String,
    /// The dimension type of the world that the client loaded.
    pub(in crate::states) kind: String,
    /// Where it last said it was, or was last put.
    pub(in crate::states) at: Option<[f64; 3]>,
    /// Set from the arrival until the next instance has placed the player.
    arriving: Option<Box<Arriving>>,
}

impl Place {
    /// The client loads this world.
    pub(in crate::states) fn enter(&mut self, ctx: &EdgeContext, world: &str) {
        world.clone_into(&mut self.world);
        world.clone_into(&mut self.label);
        ctx.dimension_type(world).clone_into(&mut self.kind);
    }
}

#[derive(Debug, Default)]
struct Arriving {
    /// The world that the next instance moves the player to, if not its default.
    world: Option<WorldInfo>,
    /// Whether it has said the game mode.
    mode: bool,
}

impl Handover {
    /// Takes the instance before off the client's screen, and returns the
    /// control of the next one.
    pub(crate) async fn arrive(
        self: Box<Self>,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        (player, operator): (Uuid, u8),
        last_death: Option<BlockPlace>,
    ) -> Result<Control, EdgeError> {
        let mut old = self.control;
        old.clear(io, ctx, player).await?;
        if let Some(session) = self.chat_session {
            ctx.roster.set_chat_session(player, session);
        }
        let mut next = Control::new(old.entity_id);
        next.teleports = old.teleports;
        next.relay = old.relay;
        next.mode = old.mode;
        next.abilities = old.abilities;
        next.operator_level = old.operator_level;
        next.last_death = last_death;
        next.awaiting = Some(UNPLACED);
        next.place = old.place;
        next.chunks.take_over(&mut old.chunks);
        next.place.arriving = Some(Box::default());
        next.others.listed_self(player);
        next.set_operator_level(io, operator).await?;
        Ok(next)
    }
}

impl Control {
    /// Removes what the client holds of this instance. Its chunks stay.
    async fn clear(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
    ) -> Result<(), EdgeError> {
        self.leave(io).await?;
        self.others.clear(io, &mut self.board, player).await?;
        self.board.clear(io).await?;
        self.environment.clear(io).await?;
        if self.menu.is_open() {
            self.menu.shut(io).await?;
        }
        if let Some(window) = self.screens.forget() {
            let container_id = VarInt(window);
            io.send(&ContainerClose { container_id }).await?;
        }
        io.send(&ClearDialog {}).await?;
        for &effect in crate::model::Effect::ALL {
            io.send(&RemoveMobEffect {
                entity_id: VarInt(self.entity_id),
                effect: VarInt(effect as i32),
            })
            .await?;
        }
        let camera_id = VarInt(self.entity_id);
        io.send(&SetCamera { camera_id }).await?;
        let distance = |d: u32| VarInt(i32::try_from(d).unwrap_or(2));
        io.send(&SetChunkCacheRadius {
            radius: distance(ctx.view_distance()),
        })
        .await?;
        io.send(&SetSimulationDistance {
            distance: distance(ctx.simulation_distance()),
        })
        .await?;
        Ok(())
    }

    /// Handles the commands that place an arriving player. Returns a command
    /// that still has to run.
    pub(super) async fn arriving(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        command: PlayerCommand,
    ) -> Result<Option<PlayerCommand>, EdgeError> {
        let Some(arriving) = &mut self.place.arriving else {
            return Ok(Some(command));
        };
        match command {
            PlayerCommand::Respawn(world) => arriving.world = Some(world),
            PlayerCommand::Teleport { position, rotation } => {
                self.place_arrived(io, ctx, player, (position, rotation))
                    .await?;
            }
            // The chunks start and no teleport came: nothing was saved of the
            // player here, so they are at the spawn point.
            c @ PlayerCommand::ViewCenter { .. } => {
                let world = arriving.world.clone();
                let worlds = &ctx.settings.worlds;
                if let Some(at) = world.or_else(|| worlds.default_world().cloned()) {
                    let at = ctx.settings.spawns.apply(&at);
                    let to = (at.spawn.into(), at.rotation);
                    self.place_arrived(io, ctx, player, to).await?;
                }
                return Ok(Some(c));
            }
            c => {
                arriving.mode |= matches!(c, PlayerCommand::GameMode(..));
                return Ok(Some(c));
            }
        }
        Ok(None)
    }

    /// The first teleport of the next instance. In the world that the client
    /// shows, it moves the player with no loading screen.
    async fn place_arrived(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        (position, rotation): ([f64; 3], [f32; 2]),
    ) -> Result<(), EdgeError> {
        let arriving = self.place.arriving.take().unwrap_or_default();
        self.awaiting = None;
        let worlds = &ctx.settings.worlds;
        let to = arriving.world.or_else(|| worlds.default_world().cloned());
        let moved = to.filter(|to| to.id != self.place.world);
        if let Some(to) = &moved {
            // Only a respawn changes the dimension type, with its sky and height.
            if ctx.dimension_type(&to.id) != self.place.kind {
                self.respawn(io, ctx, player, to, true).await?;
                self.ordered += 1;
                return self.teleport(io, position, rotation).await;
            }
            // The same kind of world: its chunks take the place of the old ones.
            self.chunks.forget_all(io).await?;
            self.place.world.clone_from(&to.id);
            self.place.at = None;
        }
        // The kernel says nothing of a spectator: that is how a client starts.
        if !arriving.mode && self.mode != GameMode::Spectator {
            let abilities = crate::model::Abilities::default();
            self.game_mode(io, player, GameMode::Spectator, abilities)
                .await?;
        }
        self.ordered += 1;
        let near = self.place.at.is_some_and(|at| {
            let squares = at.iter().zip(position).map(|(a, b)| (a - b) * (a - b));
            squares.sum::<f64>() <= NEAR * NEAR
        });
        self.teleports += 1;
        self.awaiting = Some(self.teleports);
        self.place.at = Some(position);
        let zero = || Vec3d {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let [x, y, z] = position;
        let [y_rot, x_rot] = rotation;
        let change = if near {
            PositionMoveRotation {
                position: zero(),
                delta_movement: zero(),
                y_rot: 0.0,
                x_rot: 0.0,
            }
        } else {
            PositionMoveRotation {
                position: Vec3d { x, y, z },
                delta_movement: zero(),
                y_rot,
                x_rot,
            }
        };
        io.send(&PlayerPosition {
            id: VarInt(self.teleports),
            change,
            relatives: if near { STAY } else { KEEP_VELOCITY },
        })
        .await?;
        Ok(())
    }
}
