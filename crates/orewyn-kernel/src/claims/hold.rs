//! A `held-use` claim: a player who holds an item in use on a claimed block. The plugin starts
//! it, hears of each tick and of the end, and others see the use
//! ([ADR-2117](../../../../docs/adr/ADR-2117-a-plugin-holds-an-item-in-use-on-a-block.md)).

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::packed;

use crate::kernel::blocks::place::side;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, GameMode, Hand, UseOnBlock};
use orewyn_contracts::contracts::Handle;
use orewyn_contracts::{BlockHook, PluginId};

mod tick;

/// The most ticks that a plugin can hold an item: vanilla's longest use.
const MOST_TICKS: u32 = 72_000;

/// One player's hold, as `held-steps` and `held-ends` have it.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldCall {
    /// The block that the player looks at, as a packed position.
    pub at: u64,
    /// Who holds.
    pub player: Handle,
    /// The side that the player looks at.
    pub face: u8,
    /// Where on the block the start clicked, from 0 to 1 on each axis.
    pub cursor: [f32; 3],
    /// Whether the item is in the off hand.
    pub off_hand: bool,
    /// The item, empty for an empty hand.
    pub item: String,
    /// The ticks since the start.
    pub ticks: u32,
}

/// What a player holds, if anything.
#[derive(Debug, Default)]
pub(crate) struct BlockHolding {
    held: Option<BlockHold>,
    /// The client let go while its click on a block still waited for plugins.
    released: bool,
}

/// What a player holds.
#[derive(Debug, Clone)]
pub(crate) struct BlockHold {
    plugin: PluginId,
    world: String,
    hotbar: u8,
    since: u64,
    most: u32,
    call: HeldCall,
}

impl BlockHold {
    fn hand(&self) -> Hand {
        if self.call.off_hand {
            Hand::Off
        } else {
            Hand::Main
        }
    }
}

/// A step or an end that waits for its plugin.
#[derive(Debug)]
pub(crate) struct HeldNote {
    /// By ID, as the numbers change with the claims.
    pub(super) plugin: PluginId,
    pub(super) ended: bool,
    pub(super) player: EntityId,
    pub(super) call: HeldCall,
}

impl State {
    /// A click on a block that the player reaches starts a hold. A spectator holds nothing.
    pub(crate) fn holds_on(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: Option<&ItemStack>,
    ) -> bool {
        self.game_mode(player) != GameMode::Spectator
            && self.reaches(player, used.block)
            && self.hold_claimed(player, used, hotbar, held)
    }

    /// A player right-clicks a block with `held`: whether the plugin that claims `held-use`
    /// of it takes the use and holds the item. It ends what the player held before.
    fn hold_claimed(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: Option<&ItemStack>,
    ) -> bool {
        // A client sends the off hand also after a main-hand click: the hold goes on.
        if used.hand == Hand::Off && self.block_hold_hand(player) == Some(Hand::Main) {
            return true;
        }
        // A client that holds an item sends no click, so this one gave up the hold.
        self.end_block_hold(player);
        let released = std::mem::take(&mut self.fighter(player).block.released);
        let found = self.members.get(&player).and_then(|world| {
            let chunks = self.chunks.get(world)?;
            let state = BlockView::state(chunks, used.block)?;
            let owner = chunks.ticks.claimed.owner(state, BlockHook::HeldUse)?;
            Some((world.clone(), owner))
        });
        let Some((world, owner)) = found else {
            return false;
        };
        let Some(plugin) = self.claims.id(owner).cloned() else {
            return false;
        };
        // The plugin hears of the end of the last hold before it starts another.
        self.run_claimed();
        let call = HeldCall {
            at: packed::block(used.block.into()),
            player: self.handles.ensure(player),
            face: side(used.face) as u8,
            cursor: used.cursor,
            off_hand: used.hand == Hand::Off,
            item: held.map_or_else(String::new, |h| h.kind.name.clone()),
            ticks: 0,
        };
        let asked = self.lend(&world, owner, Ask::Hold(call.clone()));
        self.run_claimed();
        let Some(Done::Hold(most @ 1..)) = asked else {
            return false;
        };
        self.fighter(player).block.held = Some(BlockHold {
            plugin,
            world,
            hotbar,
            since: self.tick,
            most: most.min(MOST_TICKS),
            call,
        });
        if released {
            self.end_block_hold(player);
        }
        true
    }

    /// The client let go of the use key.
    pub(crate) fn release_block_hold(&mut self, player: EntityId) {
        if !self.end_block_hold(player) {
            let waiting = self.actions.awaits_block_use(player);
            self.fighter(player).block.released = waiting;
        }
    }

    /// Ends what the player holds, and notes it for the plugin. Whether there was a hold.
    pub(crate) fn end_block_hold(&mut self, player: EntityId) -> bool {
        let fighter = self.melee.fighters.get_mut(&player);
        let Some(hold) = fighter.and_then(|f| f.block.held.take()) else {
            return false;
        };
        self.note_hold(player, &hold, true);
        true
    }

    fn note_hold(&mut self, player: EntityId, hold: &BlockHold, ended: bool) {
        let Some(chunks) = self.chunks.get_mut(&hold.world) else {
            return;
        };
        chunks.ticks.claimed.holds.push(HeldNote {
            plugin: hold.plugin.clone(),
            ended,
            player,
            call: hold.call.clone(),
        });
    }

    /// The hand with which a player holds an item on a block.
    pub(crate) fn block_hold_hand(&self, player: EntityId) -> Option<Hand> {
        let hold = self.melee.fighters.get(&player)?.block.held.as_ref()?;
        self.keeps_item(player, hold).then(|| hold.hand())
    }

    fn keeps_item(&self, player: EntityId, hold: &BlockHold) -> bool {
        let slot = match hold.hand() {
            Hand::Off => EquipmentSlot::OffHand,
            Hand::Main => EquipmentSlot::MainHand,
        };
        let selected = self.inventories.players.get(&player).map(|i| i.selected);
        (hold.hand() == Hand::Off || selected == Some(hold.hotbar))
            && self.item_in(player, slot).unwrap_or_default() == hold.call.item
    }
}
