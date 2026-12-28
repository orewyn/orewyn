//! What the kernel asks the edge to do for a player in play, such as messages and the
//! changes of `host:clients` ([ADR-0089](../../../../docs/adr/ADR-0089-host-clients-and-the-setback-rule.md)).

use crate::model::{Abilities, BlockPlace, GameMode, PlayerCommand, WorldInfo};
use crate::protocol::Uuid;
use crate::protocol::generated::play::clientbound::LowDiskSpaceWarning;
use crate::protocol::marker;

mod difficulty;
mod leave;
mod operator_level;
mod teleport;
mod tracked;

use super::kick;
use crate::edge::states::board::Board;
use crate::edge::states::chunks::ChunkOut;
use crate::edge::states::commands;
use crate::edge::states::dialog::DialogView;
use crate::edge::states::environment::Environment;
use crate::edge::states::menu::{MenuView, closed};
use crate::edge::states::message_clicks::MessageClicks;
use crate::edge::states::others::Others;
use crate::edge::states::plugin_packs::PluginPacks;
use crate::edge::states::relay::{self, Relay};
use crate::edge::states::window::Screens;
use crate::edge::states::{
    advancements, display, effects, fakes, particles, recipe_book, sounds, world,
};
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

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
    /// Whether the pause menu shows links that a plugin set.
    pub(super) plugin_links: bool,
    /// The resource packs of plugins.
    pub packs: PluginPacks,
    /// The sidebar and the teams.
    board: Board,
    environment: Environment,
    /// The menu that is open.
    pub menu: MenuView,
    /// The plugin dialog that awaits an answer.
    pub dialog: DialogView,
    /// The plugin clicks in messages that the client can still use.
    pub message_clicks: MessageClicks,
    /// The inventory and the container screen.
    pub screens: Screens,
    /// The signed chat of the connection.
    pub relay: Relay,
    /// The other players the client knows.
    pub(super) others: Others,
    /// The entity ID of the player itself.
    pub(super) entity_id: i32,
    /// The operator level the client was told.
    operator_level: u8,
    /// Where the player last died, which each join and respawn packet says.
    pub(super) last_death: Option<BlockPlace>,
}

mod screen;

impl Control {
    /// The control of the player with this entity ID.
    pub(crate) fn new(entity_id: i32) -> Self {
        Self {
            entity_id,
            ..Self::default()
        }
    }

    /// Who the client's entity with this ID is.
    pub(crate) fn uuid_of(&self, id: i32) -> Option<Uuid> {
        self.others.uuid_of(id)
    }

    /// The client confirmed a teleport. For the last one that the kernel
    /// ordered, returns how many it ordered, to tell the kernel.
    pub(crate) fn confirmed(&mut self, id: i32) -> Option<u32> {
        (self.awaiting == Some(id)).then(|| {
            self.awaiting = None;
            self.ordered
        })
    }

    /// Puts the client in a world. In the level that it is already in, it keeps its
    /// entities, and tracking takes them back one by one.
    async fn respawn(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        to: &WorldInfo,
        new_level: bool,
    ) -> Result<(), EdgeError> {
        self.chunks.clear();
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

    /// A setback, or a dead player brought back. Moves from before it do not count until the
    /// client confirms the new position.
    async fn put(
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

    /// Runs one command from the kernel. A kick ends the connection.
    #[allow(clippy::too_many_lines, reason = "one arm a command")]
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Statistics(s) => super::statistics::send(io, ctx, &s).await,
            PlayerCommand::LowDiskSpace => Ok(io.send(&LowDiskSpaceWarning).await?),
            PlayerCommand::MoveVehicle(at) => world::move_vehicle(io, at).await,
            PlayerCommand::Turn(to) => self.turn(io, to).await,
            PlayerCommand::Respawn(w) => self.respawn(io, ctx, player, &w, true).await,
            c @ (PlayerCommand::Teleport { .. } | PlayerCommand::Revive { .. }) => {
                self.put(io, ctx, player, c).await
            }
            PlayerCommand::TickEnd(tick) => world::ping(io, crate::model::tick_mark(tick)).await,
            PlayerCommand::Message(t) => self.message_clicks.send(io, t).await,
            PlayerCommand::Chat(line) => relay::deliver(io, ctx, self, *line).await,
            c @ (PlayerCommand::Time(_)
            | PlayerCommand::Border(_)
            | PlayerCommand::Weather(_)
            | PlayerCommand::Environment(_)) => self.environment.run(io, c).await,
            PlayerCommand::CommandTree(roots) => commands::tree(io, &roots).await,
            PlayerCommand::OperatorLevel(level) => self.set_operator_level(io, level).await,
            PlayerCommand::ReducedDebugInfo(reduced) => self.set_reduced_debug(io, reduced).await,
            PlayerCommand::LimitedCrafting(on) => operator_level::limited_crafting(io, on).await,
            PlayerCommand::Suggestions { id, found } => commands::suggestions(io, id, &found).await,
            c @ (PlayerCommand::Others(_)
            | PlayerCommand::Outline(..)
            | PlayerCommand::Vanished(_)) => self.tracked(io, ctx, player, c).await,
            PlayerCommand::TabList { header, footer } => {
                world::tab_list(io, &header, &footer).await
            }
            PlayerCommand::ServerLinks(links) => self.server_links(io, ctx, links).await,
            PlayerCommand::ResourcePack(c) => self.packs.run(io, c).await,
            PlayerCommand::Combat(c) => self.combat(io, ctx, c).await,
            PlayerCommand::Difficulty(d) => difficulty::show(io, d).await,
            PlayerCommand::Kick(reason) => kick::kick(io, &reason).await,
            PlayerCommand::Disconnect(reason) => kick::disconnect(io, &reason).await,
            PlayerCommand::Ping(id) => world::ping(io, id).await,
            PlayerCommand::Travel(travel) => super::travel::send(io, travel).await,
            PlayerCommand::Payload { channel, data } => world::payload(io, &channel, data).await,
            PlayerCommand::GameMode(mode, abilities) => {
                self.game_mode(io, player, mode, abilities).await
            }
            PlayerCommand::Abilities(a) => self.set_abilities(io, a).await,
            c @ (PlayerCommand::ViewCenter { .. }
            | PlayerCommand::Chunks(_)
            | PlayerCommand::Forget(_)
            | PlayerCommand::ViewDistance(_)
            | PlayerCommand::SimulationDistance(_)
            | PlayerCommand::ChunkChanged(_)
            | PlayerCommand::FakeBlocks(_)
            | PlayerCommand::Blocks(_)
            | PlayerCommand::BlockAck(_)) => self.chunks.run(io, ctx, c).await,
            PlayerCommand::Crack { id, pos, stage } => fakes::crack(io, id, pos, stage).await,
            PlayerCommand::Effect(e) => effects::effect(io, e).await,
            PlayerCommand::Advancements(c) => advancements::run(io, &c).await,
            c @ (PlayerCommand::ActionBar(_)
            | PlayerCommand::Title { .. }
            | PlayerCommand::ClearTitle
            | PlayerCommand::TitlePart(_)
            | PlayerCommand::BossBar { .. }
            | PlayerCommand::RemoveBossBar(_)
            | PlayerCommand::SystemMessage { .. }) => display::show(io, &mut self.bars, &c).await,
            PlayerCommand::Sound(from, sound) => {
                sounds::play(io, ctx, &self.others, from, sound).await
            }
            PlayerCommand::StopSound { name, category } => sounds::stop(io, name, category).await,
            PlayerCommand::Cooldown(group, ticks) => sounds::cooldown(io, &group, ticks).await,
            c @ (PlayerCommand::Particles(_) | PlayerCommand::Particle { .. }) => {
                particles::show(io, c).await
            }
            PlayerCommand::Board(c) => self.board.run(io, *c).await,
            PlayerCommand::Map(update) => super::maps::send(io, *update).await,
            PlayerCommand::RecipeBook(update) => recipe_book::send(io, *update).await,
            c @ (PlayerCommand::Window(_)
            | PlayerCommand::CloseWindow(_)
            | PlayerCommand::HeldSlot(_)
            | PlayerCommand::Experience(_)
            | PlayerCommand::OpenMenu(_)
            | PlayerCommand::TestStatus { .. }
            | PlayerCommand::OpenSignEditor { .. }
            | PlayerCommand::OpenBook(_)
            | PlayerCommand::ReadBook(_)
            | PlayerCommand::CloseMenu(_)) => self.screen(io, ctx, player, c).await,
            c @ (PlayerCommand::ShowDialog(_)
            | PlayerCommand::ShowRegistryDialog(_)
            | PlayerCommand::ShowInlineDialog(_)
            | PlayerCommand::CloseDialog(_)) => self.dialog.run(io, c).await,
        }
    }
}
