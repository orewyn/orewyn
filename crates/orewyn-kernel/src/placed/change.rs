//! One change of a stand or of what hangs, which plugins may refuse:
//! `orewyn:player/edit-stand` and `break-hanging`
//! ([ADR-0581](../../../../docs/adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).

use orewyn_shared::world::{PlacedBody, SavedPlaced};

use crate::kernel::entity_acts::{Asking, Held, Intent};
use crate::kernel::events::wire::{
    BREAK_HANGING, EDIT_STAND, EntityAct, StandAction, TargetEntity,
};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

/// What happens to a placed entity. A stand's slot is one of its equipment.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Change {
    Fill,
    Turn,
    Empty,
    /// Swaps what the hand holds with what a slot of a stand holds.
    Swap(usize),
    /// A name tag names a stand.
    Name,
    /// A hand breaks what hangs.
    Break,
    /// A hand hits a stand.
    Hit,
    /// A shot hits a stand, from anywhere.
    Shot,
    /// A shot knocks the item out of a frame, from anywhere.
    Knock,
    /// A shot or a blast breaks what hangs with all that it holds, from anywhere.
    Destroy,
}

/// One change that a player makes, by hand or with what they shot or lit.
#[derive(Debug, Clone)]
pub(crate) struct PlacedChange {
    pub world: String,
    pub uuid: [u8; 16],
    pub change: Change,
    /// The hand that makes it.
    pub held: Held,
}

impl State {
    /// Makes a change of a stand or of what hangs, or holds it back for the plugins.
    pub(crate) fn change_placed(&mut self, player: EntityId, change: &PlacedChange) {
        let event = match change.change {
            Change::Break | Change::Hit | Change::Shot | Change::Destroy => BREAK_HANGING,
            _ => EDIT_STAND,
        };
        let held = change.clone();
        if self
            .ask_plugins(event, |st| st.asking_placed(player, held))
            .is_some()
            && self.apply_placed(player, change).is_err()
        {
            self.show_window(player);
        }
    }

    fn asking_placed(&mut self, player: EntityId, change: PlacedChange) -> Option<Asking> {
        let world = &change.world;
        let placed = self.placed_by_uuid(world, change.uuid)?;
        let target = self.placed_number(world, change.uuid)?;
        let target = self.placed_target(world, target)?;
        let act = self.act_on(player, &placed, &change, target)?;
        Some(Asking {
            player: Some(player),
            world: world.clone(),
            act,
            intent: Intent::Placed(change),
            loot: Vec::new(),
        })
    }

    fn act_on(
        &mut self,
        player: EntityId,
        placed: &SavedPlaced,
        change: &PlacedChange,
        target: TargetEntity,
    ) -> Option<EntityAct> {
        let named = |nbt: &[u8]| self.read_item(nbt).map(|s| s.kind.name.clone());
        let held = &change.held.item;
        let (action, item) = match (change.change, &placed.body) {
            (Change::Break | Change::Hit | Change::Shot | Change::Destroy, _) => {
                let player = self.handles.ensure(player);
                return Some(EntityAct::BreakHanging { player, target });
            }
            (Change::Fill | Change::Name, _) => (StandAction::Put, held.clone()),
            (Change::Swap(_), _) if !held.is_empty() => (StandAction::Put, held.clone()),
            (Change::Turn, PlacedBody::Frame(f)) => (StandAction::Turn, named(&f.item)?),
            (Change::Empty | Change::Knock, PlacedBody::Frame(f)) => {
                (StandAction::Take, named(&f.item)?)
            }
            (Change::Swap(at), PlacedBody::Stand(s)) => {
                (StandAction::Take, named(s.equipment.get(at)?)?)
            }
            _ => return None,
        };
        Some(EntityAct::EditStand {
            player: self.handles.ensure(player),
            target,
            action,
            item,
        })
    }

    pub(super) fn read_item(&self, nbt: &[u8]) -> Option<ItemStack> {
        let data = &self.inventories.data;
        data.format.as_ref()?.read_stack(&data.table, nbt)
    }
}
