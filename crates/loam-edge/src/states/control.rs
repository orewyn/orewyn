//! What the kernel asks the edge to do for a player in play: world changes,
//! messages, and the client changes of `host:clients` (kick, setback,
//! game mode, abilities)
//! ([ADR 0111](../../../../docs/adr/0111-host-clients-and-the-setback-rule.md)).

use loam_model::{Abilities, Acted, ClientAction, GameMode, MenuId, PlayerCommand};
use loam_protocol::Uuid;
use loam_protocol::generated::play::clientbound::{
    Disconnect, GameEvent, PlayerAbilities, PlayerInfoUpdate, PlayerPosition,
};
use loam_protocol::generated::types::{
    GameType, PlayerAbilityFlags, PlayerInfoEntry, PositionMoveRotation, Vec3d,
};
use loam_protocol::{Masked, MaskedVec, VarInt, marker};

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::board::Board;
use crate::states::chunks::ChunkOut;
use crate::states::menu::MenuView;
use crate::states::{display, world};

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
                // The respawn packet makes the client a spectator again.
                if self.mode != GameMode::Spectator {
                    self.game_mode(io, player, self.mode, self.abilities)
                        .await?;
                }
                Ok(())
            }
            PlayerCommand::TickEnd(tick) => world::ping(io, loam_model::tick_mark(tick)).await,
            PlayerCommand::Message(t) => world::message(io, &t).await,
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
            PlayerCommand::Sidebar { title, lines } => self.board.sidebar(io, &title, &lines).await,
            PlayerCommand::ClearSidebar => self.board.clear_sidebar(io).await,
            PlayerCommand::Team {
                name,
                prefix,
                suffix,
                color,
                members,
            } => {
                self.board
                    .team(io, &name, [&prefix, &suffix], &color, &members)
                    .await
            }
            PlayerCommand::RemoveTeam(name) => self.board.remove_team(io, &name).await,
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

    async fn game_mode(
        &mut self,
        io: &mut Io<marker::Play>,
        player: Uuid,
        mode: GameMode,
        abilities: Abilities,
    ) -> Result<(), EdgeError> {
        self.mode = mode;
        let (game_type, param) = match mode {
            GameMode::Survival => (GameType::Survival, 0.0),
            GameMode::Creative => (GameType::Creative, 1.0),
            GameMode::Adventure => (GameType::Adventure, 2.0),
            GameMode::Spectator => (GameType::Spectator, 3.0),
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

    async fn set_abilities(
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

/// Tells the kernel that a menu closed without the client's doing.
fn closed(ctx: &EdgeContext, player: Uuid, menu: MenuId) {
    if let Some(a) = Acted::new(player, ClientAction::MenuClosed(menu)) {
        ctx.link.acted(a);
    }
}
