//! What the kernel asks the edge to do for a player in play: world changes,
//! messages, and the client changes of `host:clients` (kick, setback,
//! game mode, abilities)
//! ([ADR 0111](../../../../docs/adr/0111-host-clients-and-the-setback-rule.md)).

use crate::model::{Abilities, Acted, ClientAction, GameMode, PlayerCommand, WorldInfo};
use crate::protocol::Uuid;
use crate::protocol::generated::play::clientbound::LowDiskSpaceWarning;
use crate::protocol::generated::play::clientbound::PlayerPosition;
use crate::protocol::generated::types::{PositionMoveRotation, Vec3d};
use crate::protocol::{VarInt, marker};

use super::kick;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::board::Board;
use crate::edge::states::chunks::ChunkOut;
use crate::edge::states::commands;
use crate::edge::states::menu::{MenuView, closed};
use crate::edge::states::others::Others;
use crate::edge::states::window::{self, Screens};
use crate::edge::states::{block_view, display, effects, particles, recipe_book, sounds, world};

/// The state of the client that commands change.
#[derive(Debug, Default)]
pub(crate) struct Control {
    /// The last teleport ID sent.
    pub teleports: i32,
    /// A setback that the client has not confirmed: its moves are dropped.
    pub awaiting: Option<i32>,
    /// Teleports that the kernel ordered so far.
    ordered: u32,
    pub(super) mode: GameMode,
    pub(super) abilities: Abilities,
    /// The chunks on their way to the client.
    pub chunks: ChunkOut,
    /// The boss bars the client shows.
    bars: std::collections::BTreeSet<Uuid>,
    /// The sidebar and the teams.
    board: Board,
    /// The menu that is open.
    pub menu: MenuView,
    /// The inventory and the container screen.
    pub screens: Screens,
    /// The other players the client knows.
    others: Others,
    /// The entity ID of the player itself.
    entity_id: i32,
    /// The operator level the client was told.
    operator_level: u8,
}

impl Control {
    /// The control of the player with this entity ID.
    pub(crate) fn new(entity_id: i32) -> Self {
        Self {
            entity_id,
            ..Self::default()
        }
    }

    /// Whether a move packet from the client counts.
    pub(crate) const fn takes_moves(&self) -> bool {
        self.awaiting.is_none()
    }

    /// The client confirmed a teleport. For the last one that the kernel
    /// ordered, returns how many it ordered, to tell the kernel.
    pub(crate) fn confirmed(&mut self, id: i32) -> Option<u32> {
        (self.awaiting == Some(id)).then(|| {
            self.awaiting = None;
            self.ordered
        })
    }

    /// Puts the client in another world.
    async fn respawn(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        to: &WorldInfo,
    ) -> Result<(), EdgeError> {
        self.chunks.clear();
        self.others.respawned();
        if let Some(menu) = self.menu.forget() {
            closed(ctx, player, menu);
        }
        self.screens.forget();
        world::respawn(io, ctx, to, &mut self.teleports).await?;
        self.screens.resend_own(io).await?;
        // The respawn packet makes the client a spectator again.
        if self.mode != GameMode::Spectator {
            self.game_mode(io, player, self.mode, self.abilities)
                .await?;
        }
        // Vanilla sends the level again after each respawn.
        self.tell_operator_level(io).await
    }

    async fn tell_operator_level(&self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        super::operator::tell(io, self.entity_id, self.operator_level).await
    }

    /// Runs one command from the kernel. A kick ends the connection.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::LowDiskSpace => Ok(io.send(&LowDiskSpaceWarning).await?),
            PlayerCommand::Respawn(w) => self.respawn(io, ctx, player, &w).await,
            PlayerCommand::TickEnd(tick) => world::ping(io, crate::model::tick_mark(tick)).await,
            PlayerCommand::Message(t) => world::message(io, &t).await,
            PlayerCommand::Time { game, day, rate } => super::time::send(io, game, day, rate).await,
            PlayerCommand::Border(border) => super::border::send(io, &border).await,
            PlayerCommand::CommandTree(roots) => commands::tree(io, &roots).await,
            PlayerCommand::OperatorLevel(level) => {
                self.operator_level = level;
                self.tell_operator_level(io).await
            }
            PlayerCommand::Suggestions { id, found } => commands::suggestions(io, id, &found).await,
            PlayerCommand::Others(changes) => self.others.apply(io, ctx, changes).await,
            PlayerCommand::TabList { header, footer } => {
                world::tab_list(io, &header, &footer).await
            }
            PlayerCommand::Kick(reason) => kick::kick(io, &reason).await,
            PlayerCommand::Disconnect(reason) => kick::disconnect(io, &reason).await,
            PlayerCommand::Ping(id) => world::ping(io, id).await,
            PlayerCommand::Travel(travel) => super::travel::send(io, travel).await,
            PlayerCommand::Payload { channel, data } => world::payload(io, &channel, data).await,
            PlayerCommand::Teleport { position, rotation } => {
                self.ordered += 1;
                self.teleport(io, position, rotation).await
            }
            PlayerCommand::GameMode(mode, abilities) => {
                self.game_mode(io, player, mode, abilities).await
            }
            PlayerCommand::Abilities(a) => self.set_abilities(io, a).await,
            PlayerCommand::ViewCenter { x, z } => self.chunks.center(io, x, z).await,
            PlayerCommand::Chunks(c) => {
                self.chunks.queue(c);
                Ok(())
            }
            PlayerCommand::Forget(gone) => self.chunks.forget(io, &gone).await,
            PlayerCommand::ChunkChanged(c) => {
                let reg = ctx.settings.blocks.as_deref();
                self.chunks.changed(io, &c, reg).await
            }
            PlayerCommand::Blocks(blocks) => block_view::blocks(io, &blocks).await,
            PlayerCommand::BlockAck(n) => block_view::ack(io, n).await,
            PlayerCommand::Effect(e) => effects::effect(io, e).await,
            c @ (PlayerCommand::ActionBar(_)
            | PlayerCommand::Title { .. }
            | PlayerCommand::ClearTitle
            | PlayerCommand::BossBar { .. }
            | PlayerCommand::RemoveBossBar(_)) => display::show(io, &mut self.bars, &c).await,
            PlayerCommand::Sound(from, sound) => {
                sounds::play(io, ctx, &self.others, from, sound).await
            }
            PlayerCommand::StopSound { name, category } => sounds::stop(io, name, category).await,
            PlayerCommand::Particles(batch) => particles::batch(io, batch).await,
            PlayerCommand::Particle {
                name,
                position,
                spread,
                count,
            } => particles::spread(io, &name, position, spread, count).await,
            c @ (PlayerCommand::Sidebar { .. }
            | PlayerCommand::ClearSidebar
            | PlayerCommand::Team { .. }
            | PlayerCommand::RemoveTeam(_)) => self.board.run(io, c).await,
            PlayerCommand::RecipeBook(update) => recipe_book::send(io, *update).await,
            c @ (PlayerCommand::Window(_)
            | PlayerCommand::CloseWindow(_)
            | PlayerCommand::HeldSlot(_)
            | PlayerCommand::Experience(_)
            | PlayerCommand::OpenMenu(_)
            | PlayerCommand::CloseMenu(_)) => self.screen(io, ctx, player, c).await,
        }
    }

    /// The commands of the inventory screens and menus.
    async fn screen(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Window(w) => {
                if w.menu.is_some()
                    && let Some(menu) = self.menu.forget()
                {
                    closed(ctx, player, menu);
                }
                self.screens.show(io, &ctx.components, *w).await
            }
            PlayerCommand::CloseWindow(id) => self.screens.close(io, id).await,
            PlayerCommand::HeldSlot(slot) => window::held_slot(io, slot).await,
            PlayerCommand::Experience(e) => window::experience(io, e).await,
            PlayerCommand::OpenMenu(menu) => {
                // The menu takes the place of a container screen.
                if let Some(id) = self.screens.forget()
                    && let Some(a) = Acted::new(player, ClientAction::ContainerClosed(id))
                {
                    ctx.link.acted(a);
                }
                if let Some(old) = self
                    .menu
                    .open(io, &ctx.components, *menu, &self.screens.lower)
                    .await?
                {
                    closed(ctx, player, old);
                }
                Ok(())
            }
            PlayerCommand::CloseMenu(id) => self.menu.close(io, &id).await,
            _ => Ok(()),
        }
    }

    async fn teleport(
        &mut self,
        io: &mut Io<marker::Play>,
        [x, y, z]: [f64; 3],
        [y_rot, x_rot]: [f32; 2],
    ) -> Result<(), EdgeError> {
        self.teleports += 1;
        self.awaiting = Some(self.teleports);
        io.send(&PlayerPosition {
            id: VarInt(self.teleports),
            change: PositionMoveRotation {
                position: Vec3d { x, y, z },
                delta_movement: Vec3d {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                y_rot,
                x_rot,
            },
            relatives: 0,
        })
        .await
    }
}
