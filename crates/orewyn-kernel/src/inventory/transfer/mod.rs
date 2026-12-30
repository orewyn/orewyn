//! The one way that items move between containers without a player: hoppers, droppers,
//! dispensers, the crafter and hopper minecarts, over blocks and minecarts
//! ([ADR-0393](../../../../../docs/adr/ADR-0393-one-item-transfer-module.md)).
//!
//! It reaches the world through [`Store`], so a running instance and the simulation that the
//! recorded cases run on move items with the same code.

mod cart_tick;
pub(crate) mod composter;
mod craft;
mod dispense;
mod holder;
mod hopper;
mod jukebox;
mod live;
mod occupied;
mod sim;

use std::sync::Arc;

use orewyn_shared::world::behaviour::{Dispensed, Effect, Held, Pos, Side, Used};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::Holding;
use super::container::Kind;
use crate::kernel::chunks::WorldChunks;
use crate::model::item::ItemEntity;
use crate::model::item::{ContainerData, ItemData, ItemStack};

pub(crate) use hopper::Hoppers;
pub(crate) use jukebox::Playing;
pub(crate) use sim::{contents, disable, fill, shelve, tick as tick_simulated};

/// Keeps the random source of a dispensed item apart from those of ticks.
const USE: u64 = 0xD15F;

/// What the providers of `chunks` do with an item: the changes that they ask for, and what it
/// costs.
fn ask(chunks: &WorldChunks, used: &Dispensed<'_>) -> Option<(Reaction, Held)> {
    let [x, y, z] = used.from.map(|v| i64::from(v).cast_unsigned());
    let seed = chunks.seed().cast_unsigned();
    let mut random = TickRandom::new(&[seed, USE, chunks.now().cast_unsigned(), x, y, z]);
    let providers = chunks.providers.blocks.iter();
    let answer = providers
        .map(|p| p.dispense(chunks, used, &mut random))
        .find(|used| !matches!(used, Used::NotMine))?;
    match answer {
        Used::Done { reaction, held } => Some((reaction, held)),
        Used::NotMine | Used::Refused => None,
    }
}

/// Where a container is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Block(Pos),
    /// A minecart or chest boat of the world.
    Vehicle(Holding),
}

/// A box in the world, by its lowest and highest corner.
pub(crate) type Area = [[f64; 3]; 2];

/// The world as items move through it.
pub(crate) trait Store {
    fn chunks(&mut self) -> Option<&mut WorldChunks>;

    fn items(&self) -> Arc<ItemData>;

    /// Whether a plugin runs the station at `pos`.
    fn claimed(&mut self, _pos: Pos) -> bool {
        false
    }

    /// What the block entity at `pos` holds.
    fn read_block(&mut self, pos: Pos) -> ContainerData;

    /// Keeps the new contents and tells the comparators that read them.
    fn write_block(&mut self, pos: Pos, kind: Kind, data: &ContainerData);

    /// Fills the slots of a cart that still waits for its loot, before they are used.
    fn unpack_vehicle(&mut self, _held: Holding) {}

    /// Lets those who look into a cart see its new contents.
    fn vehicle_changed(&mut self, _held: Holding) {}

    fn read(&mut self, at: Place) -> ContainerData {
        match at {
            Place::Block(pos) => self.read_block(pos),
            Place::Vehicle(held) => {
                self.unpack_vehicle(held);
                let items = self.items();
                let chunks = self.chunks();
                chunks.map_or_else(ContainerData::default, |c| c.vehicle_contents(held, &items))
            }
        }
    }

    fn write(&mut self, at: Place, kind: Kind, data: &ContainerData) {
        match at {
            Place::Block(pos) => self.write_block(pos, kind, data),
            Place::Vehicle(held) => {
                let items = self.items();
                if let Some(chunks) = self.chunks() {
                    chunks.set_vehicle_contents(held, &items, data);
                }
                self.vehicle_changed(held);
            }
        }
    }

    /// Counts `stack` as made out of something else, for the flow of items.
    fn made(&mut self, _stack: &ItemStack) {}

    /// Throws a stack out of the front of the dispenser at `pos`.
    fn throw(&mut self, _pos: Pos, _facing: Side, _stack: ItemStack) {}

    /// Shoots the projectile of `stack` out of the dispenser at `pos`. Returns whether it did.
    fn shoot(&mut self, _pos: Pos, _facing: Side, _stack: &ItemStack) -> bool {
        false
    }

    /// Lets a mob of `kind`, without `minecraft:`, appear at `at`. Returns whether it did.
    fn spawn_mob(
        &mut self,
        _kind: &str,
        _at: [f64; 3],
        _yaw: f32,
        _data: Option<&ItemEntity>,
    ) -> bool {
        false
    }

    /// Puts primed TNT into the block at `pos`. Returns whether it did.
    fn prime(&mut self, _pos: Pos) -> bool {
        false
    }

    /// Lets the head of `stack` build a golem or the wither in the block at `pos`, or sets it
    /// on a wither's body. Returns whether it did.
    fn build(&mut self, _pos: Pos, _facing: Side, _stack: &ItemStack) -> bool {
        false
    }

    /// Lets shears cut what a mob in the block at `pos` gives. Returns whether they did.
    fn shear(&mut self, _pos: Pos) -> bool {
        false
    }

    /// Lets a brush brush a mob in the block at `pos`. Returns what that costs the brush.
    fn brush(&mut self, _pos: Pos) -> Option<u32> {
        None
    }

    /// Whether a player, a mob or an armour stand is in the block at `pos`.
    fn occupied(&mut self, _pos: Pos) -> bool {
        false
    }

    /// Puts a chest on a tamed donkey, mule or llama in the block at `pos`.
    fn load_chest(&mut self, _pos: Pos) -> bool {
        false
    }

    /// Puts one of `stack` on a player or an armour stand in the block at `pos`, into its
    /// free slot. Returns whether one took it.
    fn equip(&mut self, pos: Pos, stack: &ItemStack) -> bool {
        dispense::dress_stand(self, pos, stack)
    }

    /// Shows that an armour stand got `worn` into a slot of its equipment.
    fn dressed(&mut self, _stand: [u8; 16], _slot: usize, _worn: &[u8]) {}

    /// Lets those near `at` hear an item being put on a player, or else on a stand.
    fn equip_sound(&mut self, _at: [f64; 3], _name: &str, _player: bool) {}

    /// Lets those near `at` hear a vanilla sound of a block.
    fn sound(&mut self, _at: [f64; 3], _name: &str, _volume: f32, _pitch: f32) {}

    /// Tells the players that the block entity at `pos` changed.
    fn block_entity_written(&mut self, _pos: Pos) {}

    /// Sets whether the jukebox at `pos` holds a disc, and tells its neighbours.
    fn set_record(&mut self, pos: Pos, state: u32);

    /// Tells the neighbours of the block at `pos` that its signal changed.
    fn signal_changed(&mut self, pos: Pos);

    /// Sets the state of a block without telling its neighbours.
    fn set_state(&mut self, pos: Pos, state: u32);

    /// Lets players hear and see what happens at `pos`.
    fn effect(&mut self, _pos: Pos, _effect: Effect) {}

    /// Asks the plugin that claims the block in front of a dispenser to use `item` on it.
    /// Returns what that costs, or `None` where no plugin used it.
    fn claimed_dispense(&mut self, _front: Pos, _facing: Side, _item: &str) -> Option<Held> {
        None
    }

    /// Asks the plugin that claims the composter at `pos` whether one `item` goes into it.
    /// Returns `None` where no plugin claims it.
    fn claimed_compost(&mut self, _pos: Pos, _item: &str) -> Option<bool> {
        None
    }

    /// Uses an item as the providers of the blocks know it, and returns what that costs.
    /// `None` where none of them can.
    fn use_item(&mut self, used: &Dispensed<'_>) -> Option<Held>;

    /// Applies what a provider asks for.
    fn react(&mut self, reaction: Reaction);

    /// Offers each item stack that reaches into `area` to `take`, which returns what is left
    /// of it, until one is taken in full. Returns whether one was.
    fn pick_up(
        &mut self,
        _area: Area,
        _take: &mut dyn FnMut(&mut Self, ItemStack) -> Option<ItemStack>,
    ) -> bool {
        false
    }

    /// The kind of the container at `pos`, and where its slots are: both halves of a large
    /// chest, the first half first, or else a minecart or chest boat that reaches into the block. `None`
    /// where items cannot move into.
    fn container(&mut self, pos: Pos, skip: Option<u64>) -> Option<(Kind, Vec<Place>)> {
        let chunks = self.chunks()?;
        let block = chunks
            .container(pos)
            // A campfire has places and a lectern a book, but neither is a container.
            .filter(|found| {
                !matches!(found.0, Kind::Campfire | Kind::Lectern) && found.0.entity().is_some()
            });
        if let Some((kind, at)) = block {
            return Some((kind, at.into_iter().map(Place::Block).collect()));
        }
        // ponytail: the oldest of several carts, where vanilla picks one at random.
        let min = pos.map(f64::from);
        let cube = [min, min.map(|v| v + 1.0)];
        let cart = chunks.carts.container_in(cube, skip);
        let (held, kind) = cart.map(|(n, kind)| (Holding::Cart(n), kind)).or_else(|| {
            let boat = chunks.boats.container_in(cube);
            boat.map(|(n, kind)| (Holding::Boat(n), kind))
        })?;
        Some((kind, vec![Place::Vehicle(held)]))
    }
}
