//! What a crafter shows and signals beside its nine slots.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use super::layout::Open;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{CrafterScreen, ItemStack};

/// The slots of a crafter.
pub(crate) const SLOTS: usize = 9;

/// What the nine slots of a crafter make.
pub(crate) fn result(
    items: &crate::model::item::ItemData,
    slots: &[Option<ItemStack>],
) -> Option<crate::model::item::Made> {
    let grid: Vec<Option<&ItemStack>> = slots.iter().take(SLOTS).map(Option::as_ref).collect();
    items.recipes.make(&grid, 3, &items.table)
}

impl WorldChunks {
    /// The comparator signal of a crafter: how many of its slots are filled or disabled.
    pub(crate) fn crafter_signal(&self, pos: Pos) -> u8 {
        let data = self.live.items.as_ref();
        let read = data.and_then(|d| {
            let nbt = self.block_entity(pos)?;
            Some(d.format.as_ref()?.read(&d.table, nbt))
        });
        let Some(data) = read else { return 0 };
        let filled = data
            .items
            .iter()
            .fold(0_u16, |mask, (slot, _)| mask | 1 << slot);
        u8::try_from((filled | data.disabled).count_ones()).unwrap_or(0)
    }
}

impl State {
    /// The disabled slots of the crafter whose screen is open; zero for other screens.
    pub(super) fn disabled_slots(&self, open: &Open) -> u16 {
        match (open.kind, open.at.first()) {
            (Kind::Crafter, Some(&pos)) => self.read_container(&open.world, pos).disabled,
            _ => 0,
        }
    }

    pub(super) fn crafter_screen(&self, open: &Open) -> Option<CrafterScreen> {
        let &pos = open.at.first().filter(|_| open.kind == Kind::Crafter)?;
        let chunks = self.chunks.get(&open.world)?;
        let state = chunks.state(pos)?;
        let powered = chunks
            .registry()?
            .state(state)?
            .pairs()
            .any(|p| p == ("triggered", "true"));
        let slots = self.container_slots(&open.world, pos, 9);
        Some(CrafterScreen {
            disabled: self.disabled_slots(open),
            powered,
            result: result(&self.inventories.data, &slots).map(|m| m.stack),
        })
    }

    /// A player switches an empty slot of the open crafter on or off.
    pub(crate) fn set_slot_state(
        &mut self,
        player: EntityId,
        window: i32,
        slot: i32,
        enabled: bool,
    ) {
        let open = self.inventory(player).open.clone();
        let Some(open) = open.filter(|o| o.window == window && o.kind == Kind::Crafter) else {
            return;
        };
        let (Some(&pos), Ok(slot)) = (open.at.first(), u8::try_from(slot)) else {
            return;
        };
        let mut data = self.read_container(&open.world, pos);
        // Only an empty slot can be switched.
        if usize::from(slot) >= SLOTS || data.items.iter().any(|s| s.0 == slot) {
            return;
        }
        data.disabled = if enabled {
            data.disabled & !(1 << slot)
        } else {
            data.disabled | 1 << slot
        };
        self.write_container(&open.world, pos, open.kind, &data);
        self.show_viewers(&open.world, pos, None);
    }
}
