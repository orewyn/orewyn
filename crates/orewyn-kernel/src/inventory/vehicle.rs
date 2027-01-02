//! The screens and slots of the vehicles that hold items: container carts, chest boats and
//! the mounts of the provider.

use super::container::Kind;
use super::layout::Open;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ItemData, ItemStack};

/// The number of the first container window; plugin menus use the numbers below.
pub(super) const FIRST_WINDOW: i32 = 101;

/// The vehicle that a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holding {
    /// A container cart, by number.
    Cart(u64),
    /// A chest boat, by number.
    Boat(u64),
    /// A mount of the provider.
    Mount(EntityId),
}

impl WorldChunks {
    /// The minecart or chest boat with slots that reaches into the block at `pos`, which is
    /// not the cart `skip`.
    pub(crate) fn vehicle_container(&self, pos: Pos, skip: Option<u64>) -> Option<(Holding, Kind)> {
        // ponytail: the oldest of several carts, where vanilla picks one at random.
        let min = pos.map(f64::from);
        let cube = [min, min.map(|v| v + 1.0)];
        let cart = self.carts.container_in(cube, skip);
        cart.map(|(n, kind)| (Holding::Cart(n), kind)).or_else(|| {
            let boat = self.boats.container_in(cube);
            boat.map(|(n, kind)| (Holding::Boat(n), kind))
        })
    }

    /// What the slots of a vehicle hold.
    pub(crate) fn vehicle_contents(&self, held: Holding, items: &ItemData) -> ContainerData {
        let found = match held {
            Holding::Cart(n) => self.carts.get(n).map(|v| v.contents(items)),
            Holding::Boat(n) => self.boats.get(n).map(|v| v.contents(items)),
            // The mount keeps them itself.
            Holding::Mount(_) => None,
        };
        found.unwrap_or_default()
    }

    /// Keeps the new contents of a vehicle, so that the next save of its chunk has them.
    pub(crate) fn set_vehicle_contents(
        &mut self,
        held: Holding,
        items: &ItemData,
        data: &ContainerData,
    ) {
        match held {
            Holding::Cart(n) => self.set_cart_contents(n, items, data),
            Holding::Boat(n) => self.set_boat_contents(n, items, data),
            Holding::Mount(_) => {}
        }
    }
}

impl State {
    /// The screen kind of a vehicle of `world` that holds items.
    pub(crate) fn vehicle_kind(&self, world: &str, held: Holding) -> Option<Kind> {
        if let Holding::Mount(mob) = held {
            return self.mount_screen(world, mob);
        }
        let chunks = self.chunks.get(world)?;
        match held {
            Holding::Cart(n) => chunks.carts.get(n)?.holds(),
            Holding::Boat(n) => {
                let kind = chunks.boats.get(n)?.kind;
                kind.has_chest().then(|| Kind::Rows(kind.id()))
            }
            Holding::Mount(_) => None,
        }
    }

    fn held_contents(&self, world: &str, held: Holding) -> ContainerData {
        let items = &self.inventories.data;
        let chunks = self.chunks.get(world);
        chunks.map_or_else(ContainerData::default, |c| c.vehicle_contents(held, items))
    }

    /// Opens the screen of a vehicle of the player's world.
    // ponytail: no `container-open` event, which names a block. Upgrade path: vehicles as
    // entities that plugins see.
    pub(crate) fn open_vehicle(&mut self, player: EntityId, held: Holding) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let Some(kind) = self.vehicle_kind(&world, held) else {
            return;
        };
        self.close_screen(player, false);
        self.unpack_vehicle_loot(&world, held, Some(player));
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind,
            at: Vec::new(),
            vehicle: Some(held),
            free: false,
            claimed: false,
            choice: None,
        });
        self.show_window(player);
    }

    /// The slots of the vehicle that the screen shows; none for the screen of a block.
    pub(super) fn vehicle_slots(&self, open: &Open) -> Vec<Option<ItemStack>> {
        let Some(held) = open.vehicle else {
            return Vec::new();
        };
        if let (Holding::Mount(mob), Kind::Mount { columns }) = (held, open.kind) {
            return self.mount_screen_slots(mob, columns);
        }
        let size = open.kind.entity().map_or(0, |e| usize::from(e.1));
        self.held_slots(&open.world, held, size)
    }

    /// The `size` slots of a cart or a boat of `world`.
    pub(crate) fn held_slots(
        &self,
        world: &str,
        held: Holding,
        size: usize,
    ) -> Vec<Option<ItemStack>> {
        let mut slots = vec![None; size];
        for (at, stack) in self.held_contents(world, held).items {
            if let Some(slot) = slots.get_mut(usize::from(at)) {
                *slot = Some(stack);
            }
        }
        slots
    }

    /// Writes the slots that a click of `player` changed into the vehicle.
    pub(super) fn set_vehicle_slots(
        &mut self,
        player: EntityId,
        open: &Open,
        changes: &[(usize, Option<ItemStack>)],
    ) {
        let Some(held) = open.vehicle.filter(|_| !changes.is_empty()) else {
            return;
        };
        let mut slots = self.vehicle_slots(open);
        for (at, stack) in changes {
            if let Some(slot) = slots.get_mut(*at) {
                slot.clone_from(stack);
            }
        }
        if let Holding::Mount(mob) = held {
            self.set_mount_screen_slots(mob, &slots);
            self.show_vehicle_viewers(&open.world, held, Some(player));
            return;
        }
        self.keep_held_slots(&open.world, held, slots, Some(player));
    }

    /// Keeps the slots of a cart or a boat, and shows those who look into it but `by`.
    pub(crate) fn keep_held_slots(
        &mut self,
        world: &str,
        held: Holding,
        slots: Vec<Option<ItemStack>>,
        by: Option<EntityId>,
    ) {
        let items = slots.into_iter().enumerate();
        let data = ContainerData {
            items: items
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s?)))
                .collect(),
            ..ContainerData::default()
        };
        if let Some(chunks) = self.chunks.get_mut(world) {
            let items = &self.inventories.data;
            chunks.set_vehicle_contents(held, items, &data);
        }
        self.show_vehicle_viewers(world, held, by);
    }

    /// Shows the players who look into the vehicle what it holds now.
    pub(crate) fn show_vehicle_viewers(
        &mut self,
        world: &str,
        held: Holding,
        except: Option<EntityId>,
    ) {
        let viewers: Vec<EntityId> = self
            .inventories
            .players
            .iter()
            .filter(|(player, i)| {
                Some(**player) != except
                    && i.open
                        .as_ref()
                        .is_some_and(|o| o.world == world && o.vehicle == Some(held))
            })
            .map(|(player, _)| *player)
            .collect();
        for viewer in viewers {
            self.show_window(viewer);
        }
    }
}
