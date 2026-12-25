//! What each behaviour does: with entities through the [`Store`], or with blocks through the
//! block providers.

use orewyn_shared::world::behaviour::{BlockView, Dispensed, Held, Pos, Side};
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{BoatKind, CartKind, PlacedBody, SavedPlaced};
use uuid::Uuid;

use super::super::Store;
use super::behaviour::Behaviour;
use crate::model::item::{ItemStack, PlacedBlock};

/// Keeps the random source of what appears apart from the others.
const SALT: u64 = 0xD160;
const SHULKER: &str = "minecraft:shulker_box";
const SHULKER_SLOTS: u8 = 27;

/// What the dispenser at `pos` does with `stack`, and what that costs. `None` where it cannot.
pub(super) fn act<S: Store>(
    store: &mut S,
    pos: Pos,
    facing: Side,
    behaviour: Behaviour,
    stack: &ItemStack,
) -> Option<Held> {
    let front = facing.from(pos);
    let done = match behaviour {
        b if b.shoots() => store.shoot(pos, facing, stack),
        Behaviour::ArmorStand => stand(store, pos, facing, stack),
        Behaviour::SpawnEgg => spawn(store, pos, facing, stack),
        Behaviour::Tnt => store.prime(front),
        Behaviour::Equipment => store.equip(front, stack),
        Behaviour::Chest => store.load_chest(front),
        Behaviour::Boat => boat(store, pos, facing, stack),
        // Else it is put on, as armour is.
        Behaviour::CarvedPumpkin | Behaviour::WitherSkeletonSkull => {
            store.build(front, facing, stack) || store.equip(front, stack)
        }
        Behaviour::Minecart => cart(store, pos, facing, stack),
        // Only a bottle of water makes mud.
        Behaviour::Potion if !water(store, stack) => false,
        // A shulker box is a full block, so nothing may stand where it goes.
        Behaviour::ShulkerBox if store.occupied(front) => false,
        Behaviour::ShulkerBox => {
            let held = ask(store, pos, facing, stack)?;
            fill(store, front, stack);
            return Some(held);
        }
        // A full hive first, else a mob.
        Behaviour::Shears => {
            let hive = ask(store, pos, facing, stack);
            return hive.or_else(|| store.shear(front).then_some(Held::Damage(1)));
        }
        Behaviour::Brush => return store.brush(front).then_some(Held::Damage(16)),
        _ => return ask(store, pos, facing, stack),
    };
    done.then_some(Held::UseOne)
}

/// Whether the behaviour fails at `front` without going on to throw the item out: a full
/// respawn anchor.
pub(super) fn stops<S: Store>(store: &mut S, front: Pos, behaviour: Behaviour) -> bool {
    behaviour == Behaviour::Glowstone
        && store.chunks().is_some_and(|chunks| {
            let state = chunks.state(front);
            let registry = chunks.registry();
            state.zip(registry).is_some_and(|(id, r)| {
                r.block_name(id) == Some("minecraft:respawn_anchor")
                    && r.state(id)
                        .is_some_and(|s| s.pairs().any(|p| p == ("charges", "4")))
            })
        })
}

fn ask<S: Store>(store: &mut S, pos: Pos, facing: Side, stack: &ItemStack) -> Option<Held> {
    store.use_item(&Dispensed {
        item: &stack.kind.name,
        from: pos,
        facing,
        components: &stack.components,
    })
}

fn water<S: Store>(store: &mut S, stack: &ItemStack) -> bool {
    let format = store.items().format.clone();
    format.is_some_and(|f| f.facts(&stack.components).water_potion)
}

/// A source of its own for what the dispenser at `at` makes appear in this tick.
fn random<S: Store>(store: &mut S, at: Pos) -> TickRandom {
    let now = store.chunks().map_or(0, |c| c.now());
    let [x, y, z] = at.map(|v| i64::from(v).cast_unsigned());
    TickRandom::new(&[SALT, x, y, z, now.cast_unsigned()])
}

/// The floor of the block at `pos`, in its middle.
fn floor([x, y, z]: Pos) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// The way that a stand looks, as vanilla's `Direction.toYRot`.
const fn yaw(facing: Side) -> f32 {
    match facing {
        Side::South => 0.0,
        Side::West => 90.0,
        Side::North => 180.0,
        Side::East | Side::Down | Side::Up => 270.0,
    }
}

fn stand<S: Store>(store: &mut S, pos: Pos, facing: Side, stack: &ItemStack) -> bool {
    let at = facing.from(pos);
    // By the dispenser: two may face one block in the same tick.
    let mut random = random(store, pos);
    let entity = SavedPlaced {
        uuid: Uuid::from_u64_pair(random.next_u64(), random.next_u64()).into_bytes(),
        position: floor(at),
        rotation: [yaw(facing), 0.0],
        body: PlacedBody::Stand(Box::default()),
        nbt: Vec::new(),
        values: Vec::new(),
    };
    let format = store.items().format.clone();
    let said = stack.entity_data().zip(format);
    let entity = said
        .and_then(|(data, format)| format.stand_with(&entity, &data.nbt))
        .unwrap_or(entity);
    let added = store.chunks().is_some_and(|c| c.add_placed(entity));
    if added {
        store.sound(floor(at), "entity.armor_stand.place", 0.75, 0.8);
    }
    added
}

/// The mob of a spawn egg appears in front, on what is there unless the dispenser faces up.
fn spawn<S: Store>(store: &mut S, pos: Pos, facing: Side, stack: &ItemStack) -> bool {
    let kind = stack.kind.name.strip_prefix("minecraft:");
    let Some(kind) = kind.and_then(|n| n.strip_suffix("_spawn_egg")) else {
        return false;
    };
    let data = stack.entity_data();
    // The data of an egg may name another type than the item does.
    let kind = data
        .as_ref()
        .and_then(|d| d.kind.as_deref())
        .unwrap_or(kind);
    let at = facing.from(pos);
    let mut feet = floor(at);
    if facing != Side::Up {
        feet[1] += ground(store, at);
    }
    let turn = (random(store, pos).next_u64() % 360) as u16;
    store.spawn_mob(kind, feet, f32::from(turn), data.as_ref())
}

/// How far over the floor of the block at `at` a mob comes to stand, as vanilla moves it
/// down: onto what is in the block, else onto what is below, and at most one block down.
fn ground<S: Store>(store: &mut S, at: Pos) -> f64 {
    let Some(chunks) = store.chunks() else {
        return 0.0;
    };
    let Some(physics) = chunks.providers.physics.clone() else {
        return 0.0;
    };
    let top = |pos: Pos| {
        let boxes = chunks.state(pos).map(|s| physics.boxes(s));
        let tops = boxes.into_iter().flatten().map(|b| b.max[1]);
        tops.reduce(f64::max)
    };
    top(at).unwrap_or_else(|| top(Side::Down.from(at)).map_or(-1.0, |t| (t - 1.0).max(-1.0)))
}

fn cart<S: Store>(store: &mut S, pos: Pos, facing: Side, stack: &ItemStack) -> bool {
    let (Some(kind), Some(chunks)) = (CartKind::of(&stack.kind.name), store.chunks()) else {
        return false;
    };
    chunks.dispense_cart(pos, facing, kind)
}

fn boat<S: Store>(store: &mut S, pos: Pos, facing: Side, stack: &ItemStack) -> bool {
    let (Some(kind), Some(chunks)) = (BoatKind::of(&stack.kind.name), store.chunks()) else {
        return false;
    };
    chunks.dispense_boat(pos, facing, kind, yaw(facing))
}

/// Gives the placed shulker box what the item kept, such as its contents and its name.
fn fill<S: Store>(store: &mut S, at: Pos, stack: &ItemStack) {
    if stack.components.is_empty() {
        return;
    }
    let items = store.items();
    let block = PlacedBlock {
        block_entity: SHULKER,
        slots: SHULKER_SLOTS,
        data: false,
    };
    let (Some(format), Some(chunks)) = (&items.format, store.chunks()) else {
        return;
    };
    let old = chunks.block_entity(at).unwrap_or_default().to_vec();
    if let Some(nbt) = format.filled_by_item(&items.table, &old, &block, &stack.components) {
        chunks.set_block_entity(at, nbt);
        store.block_entity_written(at);
    }
}
