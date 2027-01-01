//! Players break and place blocks
//! ([ADR-0147](../../../../docs/adr/ADR-0147-block-changes-apply-in-the-kernel.md)).
//!
//! The edge passes dig and use-on-block on as client actions. The kernel applies them after the
//! events of the tick have been decided, changes blocks through [`write::Editor`], sends what
//! changed to every client that has the chunk, and then acknowledges the client's sequence
//! number, as vanilla does at the end of a tick.

use orewyn_shared::world::behaviour::Flags;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::kernel::explosion::Blast;
use crate::kernel::numbered::Numbered;
use crate::model::{ClientAction, GameMode, PlayerCommand};
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::{chunks::Write, store::EntityId, tick::State};

pub(crate) mod asked;
mod biomes;
pub mod causes;
mod click_block;
mod command_block;
mod grown;
pub(crate) use command_block::COMMAND_BLOCKS;
mod contacts;
mod daylight;
mod destroy;
mod dig;
pub(crate) mod effects;
mod entities;
mod experience;
mod flush;
mod game_master;
mod golem;
mod handout;
mod hang;
mod hearing;
mod held;
pub(crate) mod held_back;
pub(crate) mod held_item;
mod item_on_block;
pub(crate) mod live;
mod live_state;
mod live_use;
mod loot;
mod meal_by_hand;
mod mine;
pub mod neighbors;
pub(crate) mod paused;
pub(crate) mod pistons;
pub(crate) mod place;
mod place_cart;
mod player_destroy;
pub(crate) mod protect;
mod put;
mod sign;
pub(crate) use place::{horizontal_side_named, side, side_named};
mod changed;
pub(crate) mod reach;
pub(crate) mod react;
mod takes_up;
pub(crate) mod toucher;
mod touchers;
mod updates;
mod use_item;
pub(crate) mod write;

pub(crate) use held::uses_item;

/// What the kernel keeps about digging and placing.
#[derive(Debug, Default)]
pub(crate) struct Blocks {
    /// How many entities of structures were placed, which keeps their UUIDs apart.
    pub(crate) copied_entities: Numbered,
    /// Whether blocks stand still in the tick that runs.
    pub(crate) stand: bool,
    /// The block that a player in survival digs, and the tick it started.
    digging: BTreeMap<EntityId, (Pos, u64)>,
    /// The hotbar slot selected when each use-on-block action was queued, by action number.
    held: BTreeMap<u64, u8>,
    /// The highest sequence number to acknowledge for each player.
    acks: BTreeMap<EntityId, i32>,
    /// Changed blocks by world, to send at the end of the tick.
    pub(crate) changed: BTreeMap<String, write::Changed>,
    /// The explosions of each world that wait their turn.
    pub(crate) blasts: BTreeMap<String, VecDeque<Blast>>,
    /// Block entities that a plugin set, by world, to send at the end of the tick.
    pub(crate) entities: BTreeMap<String, BTreeSet<Pos>>,
    pub(crate) stored: BTreeSet<(String, orewyn_shared::world::ChunkPos)>, // For plugin reads.
    /// Changes that plugins decide on in the next tick.
    pub(crate) deferred: Vec<react::Deferred>,
    /// Breaks and placements that wait for plugins.
    pub(crate) asked: asked::Asked,
    /// The sign that each player's editor is open on; one for each player.
    editing: BTreeMap<EntityId, (String, Pos)>,
    /// The sign editors to open once the blocks of the tick are sent.
    editors: Vec<(EntityId, Pos, bool)>,
}

impl Blocks {
    /// Puts an explosion at the end of the queue of `world`.
    pub(crate) fn queue_blast(&mut self, world: &str, blast: Blast) {
        let queue = self.blasts.entry(world.to_owned()).or_default();
        queue.push_back(blast);
    }

    pub(crate) fn forget(&mut self, player: EntityId) {
        self.digging.remove(&player);
        self.acks.remove(&player);
        self.editing.remove(&player);
    }
}

impl State {
    /// Applies a dig or a use of an item that nothing cancelled. `seq` names the queued action.
    ///
    /// # Errors
    ///
    /// Why the world did not change; the client is told the true blocks.
    pub(crate) fn block_action(
        &mut self,
        player: EntityId,
        seq: Option<u64>,
        action: &ClientAction,
    ) -> Result<(), String> {
        // A player that cannot build, or a world without blocks: nothing was attempted, so
        // the event stays what the client says it did, and plugins react to it.
        let builds = self.builds(player);
        let result = match action {
            ClientAction::Dig(d) => {
                self.acknowledge(player, d.sequence);
                self.dig(player, d)
            }
            ClientAction::UseOnBlock(u) => {
                self.acknowledge(player, u.sequence);
                let selected = self.inventory(player).selected;
                let hotbar = seq.and_then(|s| self.blocks.held.remove(&s));
                self.use_on_block(player, u, hotbar.unwrap_or(selected))
            }
            ClientAction::UseItem(u) => {
                self.acknowledge(player, u.sequence);
                let selected = self.inventory(player).selected;
                let hotbar = seq.and_then(|s| self.blocks.held.remove(&s));
                self.use_in_air(player, u, hotbar.unwrap_or(selected))
            }
            _ => return Ok(()),
        };
        if result.is_err() {
            self.show_true_blocks(player, action);
            // The client may have used up an item on its own.
            if uses_item(action) {
                self.resend_if_holding(player);
            }
        }
        if builds { result } else { Ok(()) }
    }

    /// Whether the player is in a game mode that builds, in a world that has blocks.
    fn builds(&mut self, player: EntityId) -> bool {
        matches!(
            self.game_mode(player),
            GameMode::Creative | GameMode::Survival
        ) && self
            .members
            .get(&player)
            .is_some_and(|w| self.chunks.contains_key(w))
    }

    /// A plugin cancelled a dig or a use on a block: the client gets the true blocks back.
    pub(crate) fn refuse_block_action(
        &mut self,
        player: EntityId,
        seq: u64,
        action: &ClientAction,
    ) {
        let sequence = match action {
            ClientAction::Dig(d) => d.sequence,
            ClientAction::UseOnBlock(u) => u.sequence,
            ClientAction::UseItem(u) => u.sequence,
            _ => return,
        };
        self.blocks.held.remove(&seq);
        self.acknowledge(player, sequence);
        self.show_true_blocks(player, action);
        if uses_item(action) {
            self.resend_if_holding(player);
        }
    }

    fn acknowledge(&mut self, player: EntityId, sequence: i32) {
        let at = self.blocks.acks.entry(player).or_insert(sequence);
        *at = (*at).max(sequence);
    }

    /// Sends the blocks that the client may have changed on its own.
    fn show_true_blocks(&mut self, player: EntityId, action: &ClientAction) {
        let at = match action {
            ClientAction::Dig(d) => vec![d.block],
            ClientAction::UseOnBlock(u) => vec![u.block, side(u.face).from(u.block)],
            _ => return,
        };
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return;
        };
        let blocks: Vec<(Pos, u32)> = at
            .into_iter()
            .filter_map(|p| {
                Some((
                    p,
                    orewyn_shared::world::behaviour::BlockView::state(chunks, p)?,
                ))
            })
            .collect();
        if !blocks.is_empty() {
            self.send_command(player, PlayerCommand::Blocks(blocks));
        }
    }

    /// Sets the blocks that a plugin asked for.
    pub(crate) fn write_blocks(&mut self, world: &str, blocks: &[(Pos, u32)], updates: bool) {
        let flags = if updates { Flags::ALL } else { Flags::QUIET };
        self.write_flagged(world, blocks, flags);
    }

    /// [`Self::write_blocks`] with vanilla's flags.
    pub(crate) fn write_flagged(&mut self, world: &str, blocks: &[(Pos, u32)], flags: Flags) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.load_for_write(&self.pool, blocks.iter().map(|(p, _)| *p));
        let now: Vec<_> = blocks
            .iter()
            .filter_map(|(p, s)| chunks.hold(Write::Block(*p, *s, flags)))
            .collect();
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut editor = write::Editor::new(chunks, changed);
        for write in now {
            if let Write::Block(pos, state, flags) = write {
                editor.change(pos, state, flags);
            }
        }
    }

    pub(crate) fn game_mode(&mut self, player: EntityId) -> GameMode {
        let handle = self.handles.ensure(player);
        self.worlds
            .client(handle)
            .map(|r| r.mode)
            .unwrap_or_default()
    }
}
