//! Players break and place blocks
//! ([ADR 0195](../../../docs/adr/0195-block-changes-apply-in-the-kernel.md)).
//!
//! The edge passes dig and use-on-block on as client actions. The kernel applies them after the
//! events of the tick have been decided, changes blocks through [`write::Editor`], sends what
//! changed to every client that has the chunk, and then acknowledges the client's sequence
//! number, as vanilla does at the end of a tick.

use std::collections::BTreeMap;

use loam_model::{ClientAction, PlayerCommand};
use loam_world::behaviour::Pos;

use crate::store::EntityId;
use crate::tick::State;

mod dig;
mod flush;
pub mod neighbors;
mod place;
pub(crate) mod write;

/// The first slot of the hotbar in the player's inventory.
const HOTBAR: i16 = 36;
/// The farthest a player reaches from the eyes to a block: vanilla's 4.5 or 5 and its allowance
/// of 1.
const REACH: f64 = 6.0;
/// The height of the eyes of a standing player.
const EYES: f64 = 1.62;

/// What a player holds.
#[derive(Debug, Default)]
struct Hands {
    slot: usize,
    hotbar: [Option<i32>; 9],
}

/// What the kernel keeps about digging and placing.
#[derive(Debug, Default)]
pub(crate) struct Blocks {
    hands: BTreeMap<EntityId, Hands>,
    /// The block that a player in survival digs, and the tick it started.
    digging: BTreeMap<EntityId, (Pos, u64)>,
    /// The item held by each queued use-on-block action, by action number.
    held: BTreeMap<u64, Option<i32>>,
    /// The highest sequence number to acknowledge for each player.
    acks: BTreeMap<EntityId, i32>,
    /// Changed blocks by world, to send at the end of the tick.
    pub(crate) changed: BTreeMap<String, write::Changed>,
}

impl Blocks {
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.hands.remove(&player);
        self.digging.remove(&player);
        self.acks.remove(&player);
    }

    /// Keeps the held slot and the creative hotbar. Returns whether the action was one of
    /// those.
    pub(crate) fn hold(&mut self, player: EntityId, action: &ClientAction, creative: bool) -> bool {
        match action {
            ClientAction::HeldSlot(slot) => {
                self.hands.entry(player).or_default().slot = usize::from(*slot);
                false
            }
            ClientAction::CreativeSlot { slot, item } => {
                let at = slot
                    .checked_sub(HOTBAR)
                    .and_then(|s| usize::try_from(s).ok());
                let hands = self.hands.entry(player).or_default();
                if creative && let Some(s) = at.and_then(|i| hands.hotbar.get_mut(i)) {
                    *s = *item;
                }
                true
            }
            _ => false,
        }
    }

    /// The item in the selected slot.
    fn item(&self, player: EntityId) -> Option<i32> {
        let h = self.hands.get(&player)?;
        h.hotbar.get(h.slot).copied().flatten()
    }

    /// Remembers what was held when a use-on-block action was queued.
    pub(crate) fn queued(&mut self, player: EntityId, seq: u64, action: &ClientAction) {
        if matches!(action, ClientAction::UseOnBlock(_)) {
            let item = self.item(player);
            self.held.insert(seq, item);
        }
    }

    /// The item of a queued action, or what the player holds now.
    pub(crate) fn taken(&mut self, player: EntityId, seq: Option<u64>) -> Option<i32> {
        match seq.and_then(|s| self.held.remove(&s)) {
            Some(item) => item,
            None => self.item(player),
        }
    }
}

impl State {
    /// Applies a dig or a use on a block that nothing cancelled. `seq` names the queued action.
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
                let item = self.blocks.taken(player, seq);
                self.place(player, u, item)
            }
            _ => return Ok(()),
        };
        if result.is_err() {
            self.show_true_blocks(player, action);
        }
        if builds { result } else { Ok(()) }
    }

    /// Whether the player is in a game mode that builds, in a world that has blocks.
    fn builds(&mut self, player: EntityId) -> bool {
        use loam_model::GameMode;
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
            _ => return,
        };
        self.blocks.held.remove(&seq);
        self.acknowledge(player, sequence);
        self.show_true_blocks(player, action);
    }

    fn acknowledge(&mut self, player: EntityId, sequence: i32) {
        let at = self.blocks.acks.entry(player).or_insert(sequence);
        *at = (*at).max(sequence);
    }

    /// Sends the blocks that the client may have changed on its own.
    fn show_true_blocks(&mut self, player: EntityId, action: &ClientAction) {
        let at = match action {
            ClientAction::Dig(d) => vec![d.block],
            ClientAction::UseOnBlock(u) => vec![u.block, place::side(u.face).from(u.block)],
            _ => return,
        };
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return;
        };
        let blocks: Vec<(Pos, u32)> = at
            .into_iter()
            .filter_map(|p| Some((p, loam_world::behaviour::BlockView::state(chunks, p)?)))
            .collect();
        if !blocks.is_empty() {
            self.send_command(player, PlayerCommand::Blocks(blocks));
        }
    }

    /// Sets the blocks that a plugin asked for.
    pub(crate) fn write_blocks(&mut self, world: &str, blocks: &[(Pos, u32)], updates: bool) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.load_for_write(&self.pool, blocks);
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut editor = write::Editor { chunks, changed };
        for (pos, state) in blocks {
            editor.set(*pos, *state, updates);
        }
    }

    /// Whether the player is close enough to the block and its game mode lets it build.
    /// Returns whether it builds in creative mode.
    fn may_build(&mut self, player: EntityId, [x, y, z]: Pos) -> Result<bool, String> {
        use loam_model::GameMode;
        let creative = match self.game_mode(player) {
            GameMode::Creative => true,
            GameMode::Survival => false,
            other => return Err(format!("no building in {} mode", other.name())),
        };
        let p = self
            .parts
            .positions
            .get(&player)
            .ok_or("the player is nowhere")?;
        let off = |eye: f64, low: i32| {
            let low = f64::from(low);
            (low - eye).max(eye - low - 1.0).max(0.0)
        };
        let (dx, dy, dz) = (off(p.x, x), off(p.y + EYES, y), off(p.z, z));
        if dx * dx + dy * dy + dz * dz > REACH * REACH {
            return Err("out of reach".to_owned());
        }
        Ok(creative)
    }

    pub(crate) fn game_mode(&mut self, player: EntityId) -> loam_model::GameMode {
        let handle = self.handles.ensure(player);
        self.worlds
            .client(handle)
            .map(|r| r.mode)
            .unwrap_or_default()
    }
}
