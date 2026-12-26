//! Items and experience orbs that lie loose in a world
//! ([ADR-0260](../../../../../docs/adr/ADR-0260-loose-items-and-orbs.md)). Each is an entity of
//! [`crate::kernel::entities`] with a [`Loose`] part, so clients see it through entity tracking.

mod experience;
mod merge;
mod pickup;
mod step;
mod thrown;
pub(crate) use step::block_of;

pub(crate) use step::size_of;

use crate::model::MetadataValue;
use crate::model::item::ItemStack;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use crate::kernel::entities::Entity;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The metadata index of the stack of an item and of the value of an orb.
pub(crate) const CONTENT: u8 = 8;
/// Ticks before a player can pick up what a player threw, and what a block dropped.
const THROWN_DELAY: u32 = 40;
const BLOCK_DELAY: u32 = 10;
/// The height of the eyes of a standing player.
const EYES: f64 = 1.62;
/// Keeps the random source of drops apart from those of the ticks.
const SALT: u64 = 0xD809;

/// What a loose entity is.
#[derive(Debug, Clone)]
pub(crate) enum Content {
    Item(ItemStack),
    Orb(u32),
}

/// The part of an entity that the kernel moves, and lets players pick up.
#[derive(Debug, Clone)]
pub(crate) struct Loose {
    pub content: Content,
    /// Ticks that it has been simulated.
    pub age: u32,
    /// Ticks until a player can pick it up.
    pub delay: u32,
}

impl Loose {
    /// The stack of an item entity; `None` for an orb.
    pub(crate) fn item(&self) -> Option<&ItemStack> {
        match &self.content {
            Content::Item(stack) => Some(stack),
            Content::Orb(_) => None,
        }
    }
}

/// What the kernel keeps about loose entities between ticks.
#[derive(Debug, Default)]
pub(crate) struct Drops {
    /// How many were made, which numbers them.
    made: u64,
    /// The pickups of this tick, for tracking to show.
    pub collected: Vec<Collected>,
    /// The tick from which each player takes the next orb.
    pub orb_after: std::collections::BTreeMap<EntityId, u64>,
    /// The tick until which each player has used up its creative drops.
    spent: std::collections::BTreeMap<EntityId, u64>,
}

/// Vanilla's throttle of creative drops: each costs 20 ticks, and 1480 may be owed.
const DROP_COST: u64 = 20;
const DROP_OWED: u64 = 1480;

impl Drops {
    /// Whether a creative client may make one more item now.
    pub(crate) fn allow_creative(&mut self, player: EntityId, tick: u64) -> bool {
        let until = self.spent.entry(player).or_default();
        let next = (*until).max(tick) + DROP_COST;
        let allowed = next - tick < DROP_OWED;
        if allowed {
            *until = next;
        }
        allowed
    }

    pub(crate) fn forget(&mut self, player: EntityId) {
        self.orb_after.remove(&player);
        self.spent.remove(&player);
    }
}

/// One pickup.
#[derive(Debug)]
pub(crate) struct Collected {
    pub world: String,
    pub entity: EntityId,
    pub collector: Uuid,
    pub amount: u32,
}

/// A number from 0 to 1.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit")]
fn unit(random: &mut TickRandom) -> f64 {
    (random.next_u64() >> 40) as f64 / f64::from(1_u32 << 24)
}

impl State {
    /// A random source that is its own for each new drop.
    fn drop_random(&self) -> TickRandom {
        TickRandom::new(&[self.tick, SALT, self.entities.drops.made])
    }

    /// Puts a loose entity into a world.
    fn spawn_loose(&mut self, world: &str, position: [f64; 3], velocity: [f64; 3], loose: Loose) {
        let (kind, value) = match &loose.content {
            Content::Item(stack) => ("item", MetadataValue::Item(stack.clone())),
            Content::Orb(value) => (
                "experience_orb",
                MetadataValue::Int(i32::try_from(*value).unwrap_or(i32::MAX)),
            ),
        };
        let Some(kind) = EntityKind::by_name(kind) else {
            return;
        };
        self.entities.drops.made += 1;
        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let uuid = Uuid::from_u64_pair(hash, self.entities.drops.made);
        let id = self.staged.spawn(&mut self.store, world);
        let mut entity = Entity::new(world.to_owned(), uuid, kind, position);
        entity.velocity = velocity;
        entity.metadata = vec![(CONTENT, value)];
        entity.loose = Some(loose);
        self.entities.add(id, entity);
        self.inventories.flow.spawned(uuid);
        self.raise_entity(crate::kernel::entities::SPAWNED, id);
    }

    /// Throws a stack from a player's hands, the way the player looks.
    pub(crate) fn throw_item(&mut self, player: EntityId, stack: ItemStack) {
        let (Some(world), Some(at)) = (
            self.members.get(&player).cloned(),
            self.activity.positions.get(&player).copied(),
        ) else {
            return;
        };
        let mut random = self.drop_random();
        let (yaw, pitch) = (
            f64::from(at.yaw).to_radians(),
            f64::from(at.pitch).to_radians(),
        );
        let turn = unit(&mut random) * std::f64::consts::TAU;
        let spread = 0.02 * unit(&mut random);
        let lift = (unit(&mut random) - unit(&mut random)) * 0.1;
        let velocity = [
            -yaw.sin() * pitch.cos() * 0.3 + turn.cos() * spread,
            -pitch.sin() * 0.3 + 0.1 + lift,
            yaw.cos() * pitch.cos() * 0.3 + turn.sin() * spread,
        ];
        let [x, y, z] = at.block();
        let loose = Loose {
            content: Content::Item(stack),
            age: 0,
            delay: THROWN_DELAY,
        };
        self.spawn_loose(&world, [x, y + EYES - 0.3, z], velocity, loose);
    }

    /// Throws a stack from where a player died, in any direction.
    pub(crate) fn scatter_item(&mut self, player: EntityId, stack: ItemStack) {
        let (Some(world), Some(at)) = (
            self.members.get(&player).cloned(),
            self.activity.positions.get(&player).copied(),
        ) else {
            return;
        };
        let mut random = self.drop_random();
        let power = unit(&mut random) * 0.5;
        let turn = unit(&mut random) * std::f64::consts::TAU;
        let velocity = [-turn.sin() * power, 0.2, turn.cos() * power];
        let [x, y, z] = at.block();
        let loose = Loose {
            content: Content::Item(stack),
            age: 0,
            delay: THROWN_DELAY,
        };
        self.spawn_loose(&world, [x, y + EYES - 0.3, z], velocity, loose);
    }

    /// Drops a stack from the block at `pos`, which is where containers spill what they held
    /// and where broken blocks drop their loot.
    pub(crate) fn drop_from_block(&mut self, world: &str, [x, y, z]: Pos, stack: ItemStack) {
        let mut random = self.drop_random();
        let mut within = || 0.25 + unit(&mut random) * 0.5;
        let position = [
            f64::from(x) + within(),
            f64::from(y) + within() - 0.125,
            f64::from(z) + within(),
        ];
        self.pop_item(world, position, stack, random);
    }

    /// Drops a stack at `position`, where a mob died.
    pub(crate) fn drop_from_mob(&mut self, world: &str, position: [f64; 3], stack: ItemStack) {
        let random = self.drop_random();
        self.pop_item(world, position, stack, random);
    }

    /// Puts an item on its way with vanilla's small hop. `random` is where the position came
    /// from, so that the velocity does not repeat its numbers.
    fn pop_item(
        &mut self,
        world: &str,
        position: [f64; 3],
        stack: ItemStack,
        mut random: TickRandom,
    ) {
        let velocity = [
            unit(&mut random) * 0.2 - 0.1,
            0.2,
            unit(&mut random) * 0.2 - 0.1,
        ];
        let loose = Loose {
            content: Content::Item(stack),
            age: 0,
            delay: BLOCK_DELAY,
        };
        self.spawn_loose(world, position, velocity, loose);
    }

    /// Drops a stack from a mob, as vanilla's `Entity.spawnAtLocation`.
    pub(crate) fn drop_from_entity(&mut self, world: &str, at: [f64; 3], stack: ItemStack) {
        let mut random = self.drop_random();
        let mut aside = || unit(&mut random) * 0.2 - 0.1;
        let velocity = [aside(), 0.2, aside()];
        let loose = Loose {
            content: Content::Item(stack),
            age: 0,
            delay: BLOCK_DELAY,
        };
        self.spawn_loose(world, at, velocity, loose);
    }
}
