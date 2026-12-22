//! What the kernel asks the edge to do for a player in play: world changes,
//! messages, and the client changes of `host:clients` (kick, setback,
//! game mode, abilities)
//! ([ADR 0111](../../../../docs/adr/0111-host-clients-and-the-setback-rule.md)).

use loam_model::{Abilities, Acted, ClientAction, GameMode, MenuId, PlayerCommand};
use loam_protocol::Uuid;
use loam_protocol::generated::play::clientbound::{Disconnect, PlayerPosition};
use loam_protocol::generated::types::{PositionMoveRotation, Vec3d};
use loam_protocol::{VarInt, marker};

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::block_view;
use crate::states::board::Board;
use crate::states::chunks::ChunkOut;
use crate::states::commands;
use crate::states::menu::MenuView;
use crate::states::{display, world};

mod mode;

/// Game event: the client's game mode changes to the parameter.
const CHANGE_GAME_MODE: u8 = 3;

/// The state of the client that commands change.
#[derive(Debug, Default)]
pub(crate) struct Control {
    /// The last teleport ID sent.
    pub teleports: i32,
    /// A setback that the client has not confirmed: its moves are dropped.
    pub awaiting: Option<i32>,
    /// Teleports that the kernel ordered so far.
    ordered: u32,
    mode: GameMode,
    abilities: Abilities,
    chunks: ChunkOut,
    /// The boss bars the client shows.
    bars: std::collections::BTreeSet<Uuid>,
    /// The sidebar and the teams.
    board: Board,
    /// The menu that is open.
    pub menu: MenuView,
}

impl Control {
    /// The state of a client that joins in `mode`.
    pub(crate) fn new(mode: GameMode) -> Self {
        Self {
            mode,
            abilities: Abilities::of(mode),
            ..Self::default()
        }
    }

    /// Whether a move packet from the client counts.
    pub(crate) const fn takes_moves(&self) -> bool {
        self.awaiting.is_none()
    }

    /// Once a tick: sends the next batch of chunks, if the client is ready.
    pub(crate) async fn pump(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
    ) -> Result<(), EdgeError> {
        self.chunks.pump(io, ctx).await
    }

    /// The client took a batch and says how many chunks a tick it can take.
    pub(crate) fn batch_received(&mut self, rate: f32) {
        self.chunks.acked(rate);
    }

    /// The client confirmed a teleport. For the last one that the kernel
    /// ordered, returns how many it ordered, to tell the kernel.
    pub(crate) fn confirmed(&mut self, id: i32) -> Option<u32> {
        (self.awaiting == Some(id)).then(|| {
            self.awaiting = None;
            self.ordered
        })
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
            PlayerCommand::Respawn(w) => {
                self.chunks.clear();
                if let Some(menu) = self.menu.forget() {
                    closed(ctx, player, menu);
                }
                world::respawn(io, ctx, &w, &mut self.teleports).await?;
                // The respawn packet puts the client back in the mode that it joined in.
                if self.mode != ctx.settings.game_mode {
                    self.game_mode(io, player, self.mode, self.abilities)
                        .await?;
                }
                Ok(())
            }
            PlayerCommand::TickEnd(tick) => world::ping(io, loam_model::tick_mark(tick)).await,
            PlayerCommand::Message(t) => world::message(io, &t).await,
            PlayerCommand::Time { game, day } => super::time::send(io, game, day).await,
            PlayerCommand::CommandTree(roots) => commands::tree(io, &roots).await,
            PlayerCommand::Suggestions { id, found } => commands::suggestions(io, id, &found).await,
            PlayerCommand::TabList { header, footer } => {
                world::tab_list(io, &header, &footer).await
            }
            PlayerCommand::Kick(reason) => {
                let _ = io
                    .send(&Disconnect {
                        reason: world::component(&reason)?,
                    })
                    .await;
                io.shutdown().await;
                Err(EdgeError::Refused(format!("kicked: {}", reason.to_plain())))
            }
            PlayerCommand::Ping(id) => world::ping(io, id).await,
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
            PlayerCommand::ChunkChanged(c) => self.chunks.changed(io, &c).await,
            PlayerCommand::Blocks(blocks) => block_view::blocks(io, &blocks).await,
            PlayerCommand::BlockAck(n) => block_view::ack(io, n).await,
            c @ (PlayerCommand::ActionBar(_)
            | PlayerCommand::Title { .. }
            | PlayerCommand::ClearTitle
            | PlayerCommand::BossBar { .. }
            | PlayerCommand::RemoveBossBar(_)) => display::show(io, &mut self.bars, &c).await,
            PlayerCommand::Particle {
                name,
                position,
                spread,
                count,
            } => display::particles(io, &name, position, spread, count).await,
            c @ (PlayerCommand::Sidebar { .. }
            | PlayerCommand::ClearSidebar
            | PlayerCommand::Team { .. }
            | PlayerCommand::RemoveTeam(_)) => self.board.run(io, c).await,
            PlayerCommand::OpenMenu(menu) => {
                if let Some(old) = self.menu.open(io, *menu).await? {
                    closed(ctx, player, old);
                }
                Ok(())
            }
            PlayerCommand::CloseMenu(id) => self.menu.close(io, &id).await,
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

/// Tells the kernel that a menu closed without the client's doing.
fn closed(ctx: &EdgeContext, player: Uuid, menu: MenuId) {
    if let Some(a) = Acted::new(player, ClientAction::MenuClosed(menu)) {
        ctx.link.acted(a);
    }
}
