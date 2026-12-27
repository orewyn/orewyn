//! A spawn egg in a player's or a dispenser's hand: its mob appears beside a clicked block or
//! in the water or lava that the player looks at, and a spawner takes the mob as its own.

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::game_rules::SPAWNER_BLOCKS_WORK;
use orewyn_shared::world::rays::{Blocks, Fluids, Shape};
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::boat::Sea;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::inventory::OFF_HAND;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemEntity, ItemStack};
use crate::model::statistics::StatType;
use crate::model::{Hand, Message, PlayerCommand, UseOnBlock};

/// Keeps the random source of the way that a new mob looks apart from the others.
const SALT: u64 = 0xE660;

/// The type of the mob of a spawn egg, without `minecraft:`, and what the egg says of it.
/// `None` for another item.
pub(crate) fn egg_of(stack: &ItemStack) -> Option<(String, Option<ItemEntity>)> {
    let name = stack.kind.name.strip_prefix("minecraft:")?;
    let item = name.strip_suffix("_spawn_egg")?;
    let data = stack.entity_data();
    // The data of an egg may name another type than the item does.
    let kind = data.as_ref().and_then(|d| d.kind.as_deref());
    Some((kind.unwrap_or(item).to_owned(), data))
}

impl WorldChunks {
    /// The top of what collides in the block at `pos`, from the floor of that block. `None`
    /// where nothing does, and in a world without physics.
    fn collision_top(&self, pos: Pos) -> Option<f64> {
        let physics = self.providers.physics.as_ref()?;
        let tops = physics.boxes(self.state(pos)?).iter().map(|b| b.max[1]);
        tops.reduce(f64::max)
    }

    /// How far over the floor of the block at `at` a mob comes to stand, as vanilla moves it
    /// down: onto what is in the block, else onto what is below, and at most one block down.
    pub(crate) fn standing_height(&self, at: Pos) -> f64 {
        if self.providers.physics.is_none() {
            return 0.0;
        }
        self.collision_top(at).unwrap_or_else(|| {
            let below = self.collision_top(Side::Down.from(at));
            below.map_or(-1.0, |t| (t - 1.0).max(-1.0))
        })
    }
}

impl State {
    /// A spawn egg used on a block: a spawner takes its mob, and beside any other block the
    /// mob appears. Returns `false` where the item is no egg.
    pub(crate) fn egg_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: &ItemStack,
        creative: bool,
    ) -> Result<bool, String> {
        let Some((kind, data)) = egg_of(held) else {
            return Ok(false);
        };
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let world = world.clone();
        if self.spawner_at(&world, used.block).is_some() {
            self.egg_on_spawner(player, &world, used.block, held)?;
        } else {
            let chunks = self.chunks.get(&world).ok_or("this world has no blocks")?;
            let face = crate::kernel::blocks::side(used.face);
            // ponytail: a trial spawner takes no mob yet, and gets none beside it either.
            // Upgrade path: with the waves of trial spawners (#1312).
            if chunks.block_name_at(used.block) == Some("minecraft:trial_spawner") {
                return Err("a trial spawner takes no egg yet".to_owned());
            }
            // Into the clicked block itself where nothing in it collides, such as grass.
            // Without physics nothing is known to collide, so always beside it.
            let open =
                chunks.providers.physics.is_some() && chunks.collision_top(used.block).is_none();
            let cell = if open {
                used.block
            } else {
                face.from(used.block)
            };
            let height = if face == Side::Up && cell != used.block {
                chunks.standing_height(cell)
            } else {
                chunks.collision_top(cell).unwrap_or(0.0)
            };
            self.may_change_all(player, [cell])?;
            if !self.hatch_egg(player, &world, (&kind, data.as_ref()), (cell, height)) {
                return Err("no mob of this egg can appear here".to_owned());
            }
        }
        self.used_egg(player, (Hand::Main, hotbar), held, creative);
        Ok(true)
    }

    /// A spawn egg used in the air: its mob appears in the water or lava source that the
    /// player looks at. Returns whether it did.
    ///
    /// `ponytail:` an egg used on a mob of its own type makes no baby. Upgrade path: a use
    /// of an entity that spawns a young one of it.
    pub(crate) fn egg_on_fluid(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
        rotation: [f32; 2],
    ) -> bool {
        let slot = match hand {
            Hand::Main => 36 + usize::from(hotbar),
            Hand::Off => OFF_HAND,
        };
        let held = self.inventory(player).own.get(slot).and_then(Clone::clone);
        let Some((held, (kind, data))) = held.and_then(|s| Some((s.clone(), egg_of(&s)?))) else {
            return false;
        };
        let Some(cell) = self.fluid_in_sight(player, rotation) else {
            return false;
        };
        let Ok(creative) = self.may_build(player, cell) else {
            return false;
        };
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let hatched = self.hatch_egg(player, &world, (&kind, data.as_ref()), (cell, 0.0));
        if hatched {
            self.used_egg(player, (hand, hotbar), &held, creative);
        }
        hatched
    }

    /// The block of water or lava that the player looks at and can reach.
    fn fluid_in_sight(&mut self, player: EntityId, rotation: [f32; 2]) -> Option<Pos> {
        let (eyes, end) = self.sight(player, rotation)?;
        let world = self.members.get(&player)?;
        let chunks = self.chunks.get(world)?;
        let physics = chunks.providers.physics.clone()?;
        let what = Blocks {
            shape: Shape::Outline,
            fluids: Fluids::Sources,
            through: Vec::new(),
        };
        let sea = Sea {
            chunks,
            physics: &*physics,
        };
        let hit = physics.trace(&sea, eyes, end, &what)?;
        let name = chunks.block_name_at(hit.pos)?;
        // A waterlogged block is no fluid block, as in vanilla.
        matches!(name, "minecraft:water" | "minecraft:lava").then_some(hit.pos)
    }

    /// The mob of an egg appears `height` over the floor of the block at `cell`, looking any
    /// way. Returns whether it did.
    fn hatch_egg(
        &mut self,
        player: EntityId,
        world: &str,
        (kind, data): (&str, Option<&ItemEntity>),
        ([x, y, z], height): (Pos, f64),
    ) -> bool {
        let feet = [
            f64::from(x) + 0.5,
            f64::from(y) + height,
            f64::from(z) + 0.5,
        ];
        let turn = (TickRandom::new(&[SALT, self.tick, player.0]).next_u64() % 360) as u16;
        self.spawn_from_item(world, kind, feet, f32::from(turn), data)
    }

    /// Gives the spawner at `at` the mob of the egg.
    ///
    /// `ponytail:` only the type of the egg counts, not the entity data that an operator's
    /// egg may carry. Upgrade path: its `entity_data` component as the spawn data.
    fn egg_on_spawner(
        &mut self,
        player: EntityId,
        world: &str,
        at: Pos,
        held: &ItemStack,
    ) -> Result<(), String> {
        if !self.rules_of(world).bool(SPAWNER_BLOCKS_WORK) {
            let message = Message::key("advMode.notEnabled.spawner");
            let command = PlayerCommand::SystemMessage {
                message,
                overlay: false,
            };
            self.send_command(player, command);
            return Err("spawners do not work in this world".to_owned());
        }
        let kind = held.kind.name.strip_suffix("_spawn_egg");
        let kind = kind.ok_or("this is no spawn egg")?;
        let format = self.inventories.data.format.clone();
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        let (format, old) = format
            .zip(chunks.block_entity(at))
            .ok_or("the spawner holds nothing")?;
        let new = format.with_spawner_mob(old, kind);
        chunks.set_block_entity(at, new);
        self.block_entity_written(world, at);
        Ok(())
    }

    /// Takes the egg from the hand after its use, but not in creative mode.
    fn used_egg(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        held: &ItemStack,
        creative: bool,
    ) {
        self.swing(player, hand);
        self.count(player, StatType::Used, &held.kind.name, 1);
        if !creative {
            self.inventory(player).use_one_of(hand, hotbar);
            self.show_window(player);
        }
    }
}
