//! Reeling in.

use crate::kernel::item_flow::Cause;
use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::loot::{FishingLoot, LootStack};

use super::{Bobber, Phase, between};
use crate::kernel::advancements::item as deed_item;
use crate::kernel::drops::{Loose, block_of};
use crate::kernel::entity_acts::Decided;
use crate::kernel::events::wire::Change;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, ItemTable};
use crate::model::{Deed, Effect, SoundCategory};

/// The entity event that has a client pull what the bobber hangs on.
const PULL: i8 = 31;
/// The items that count as a caught fish: vanilla's `#fishes`.
const FISHES: [&str; 4] = [
    "minecraft:cod",
    "minecraft:salmon",
    "minecraft:tropical_fish",
    "minecraft:pufferfish",
];

impl State {
    /// Takes the bobber in, and returns the durability that it costs the rod.
    pub(super) fn reel_in(&mut self, player: EntityId, rod: &ItemStack, decided: Decided) -> u32 {
        let Some(mut bobber) = self.projectiles.bobbers.remove(&player) else {
            return 0;
        };
        let Some(e) = self.entities.all.get(&bobber.entity) else {
            return 0;
        };
        let (world, position) = (e.world().clone(), e.position);
        let was_baited = bobber.baited.is_some();
        let mut cost = 0;
        let (mut catch, mut points) = (Vec::new(), 0);
        if let Phase::Hooked(target) = bobber.phase {
            cost = self.pull(player, &world, &bobber, target, rod);
        } else if let Some(baited) = bobber.baited.take() {
            (catch, points) = (baited.catch, baited.experience);
            cost = baited.wear;
        } else if bobber.nibble > 0 {
            (catch, points) = match decided.drops {
                Some(_) => (Vec::new(), 0),
                None => self.haul(player, &world, &mut bobber, position, rod),
            };
            cost = 1;
        }
        // What the plugins decided stands, on whatever the line came in.
        if let Some(drops) = decided.drops {
            (catch, points) = (drops, decided.experience.unwrap_or_default());
        }
        self.bring_up(player, &world, position, rod, (catch, points));
        // A plugin that baited the line set what it costs.
        if bobber.on_ground && !was_baited {
            cost = 2;
        }
        self.show_line(player, None);
        self.remove_entity(bobber.entity);
        let at = self.activity.positions.get(&player).map(Position::block);
        if let Some(at) = at {
            let pitch = 0.4 / (between(&mut bobber.random, 0.0, 0.4) + 0.8);
            let name = "entity.fishing_bobber.retrieve";
            self.sound_near(&world, at, name, SoundCategory::Neutral, (1.0, pitch));
        }
        cost
    }

    /// Pulls what the bobber hangs on towards its player.
    fn pull(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &Bobber,
        target: EntityId,
        rod: &ItemStack,
    ) -> u32 {
        let hook = self.entities.all.get(&bobber.entity).map(|e| e.position);
        let at = self.activity.positions.get(&player).map(Position::block);
        let (Some(hook), Some(at)) = (hook, at) else {
            return 0;
        };
        let way = [0, 1, 2].map(|a| (at[a] - hook[a]) * 0.1);
        // A client moves its own player when it is told of the pull.
        self.tracking.status(world.to_owned(), bobber.entity, PULL);
        if self.uuid_of(target).is_some() {
            let change = Change::Push {
                velocity: way,
                adds: true,
            };
            self.report(target, change);
        }
        let mut item = None;
        // A knot is held by its fence.
        let free = !self.entities.knots.contains(&target);
        // `ponytail:` an armour stand stays where it is, for it has no physics. Upgrade path:
        // stands that fall and are pushed.
        if let Some(e) = self.entities.all.get_mut(&target).filter(|_| free) {
            if let Some(mob) = e.living.as_mut() {
                mob.velocity = [0, 1, 2].map(|a| mob.velocity[a] + way[a]);
            }
            e.velocity = [0, 1, 2].map(|a| e.velocity[a] + way[a]);
            // A thing in flight moves by the speed of its flight.
            if let Some(shot) = e.shot.as_mut() {
                shot.flight.velocity = e.velocity;
            }
            e.pushed = true;
            item = e.loose.as_ref().and_then(Loose::item).map(deed_item);
        }
        self.shove_vehicle(world, target, way);
        self.shove_faller(world, target, way);
        let cost = if item.is_some() { 3 } else { 5 };
        let rod = deed_item(rod);
        self.deed(player, || Deed::Fished { rod, item });
        cost
    }

    /// What bit, with its experience.
    pub(super) fn haul(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
        position: [f64; 3],
        rod: &ItemStack,
    ) -> (Vec<ItemStack>, u32) {
        let catch = self.catch(player, world, bobber, position, rod);
        let points = catch.iter().map(|_| 1 + bobber.random.next_below(6)).sum();
        (catch, points)
    }

    /// Flings the catch to its player, with its experience.
    fn bring_up(
        &mut self,
        player: EntityId,
        world: &str,
        position: [f64; 3],
        rod: &ItemStack,
        (catch, points): (Vec<ItemStack>, u32),
    ) {
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        let way = [0, 1, 2].map(|a| at[a] - position[a]);
        let far = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        let velocity = [way[0] * 0.1, way[1] * 0.1 + far.sqrt() * 0.08, way[2] * 0.1];
        for stack in catch {
            let caught = deed_item(&stack);
            let used = deed_item(rod);
            self.deed(player, || Deed::Fished {
                rod: used,
                item: Some(caught),
            });
            if FISHES.contains(&&*stack.kind.name) {
                self.interacted(player, "fish_caught");
            }
            self.making(Cause::Loot, |st| {
                st.fling_item(world, position, velocity, stack);
            });
        }
        if points > 0 {
            self.award_experience(world, [at[0], at[1] + 0.5, at[2] + 0.5], points);
        }
    }

    /// Rolls vanilla's fishing table.
    fn catch(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &Bobber,
        position: [f64; 3],
        rod: &ItemStack,
    ) -> Vec<ItemStack> {
        let (Some(format), Some(book), Some(chunks)) = (
            self.inventories.data.format.clone(),
            self.worlds.loot_book(),
            self.chunks.get(world),
        ) else {
            return Vec::new();
        };
        let seed = chunks.seed();
        let biome = chunks.biome(block_of(position));
        let biome = biome.and_then(|id| self.commands.biomes.get(id as usize).cloned());
        let tool = LootStack {
            item: rod.kind.name.clone(),
            count: 1,
            components: "{}".to_owned(),
        };
        let effect = |wanted| {
            let living = self.living_of(player);
            let mut effects = living.into_iter().flat_map(|l| l.effects.iter());
            let found = effects.find(|e| e.effect == wanted);
            found.map_or(0, |e| i32::from(e.amplifier) + 1)
        };
        let luck = bobber.luck + effect(Effect::Luck) - effect(Effect::Unluck);
        #[expect(clippy::cast_precision_loss, reason = "a few levels")]
        let loot = FishingLoot {
            table: "minecraft:gameplay/fishing",
            world,
            world_seed: seed,
            plugin: None,
            tool: &tool,
            luck: luck as f32,
            open_water: bobber.open_water,
            biome: biome.as_deref(),
        };
        let rolled = match book.fishing(loot) {
            Ok(rolled) => rolled,
            Err(why) => {
                tracing::warn!(exception.message = %why, "nothing was caught");
                return Vec::new();
            }
        };
        let items: std::sync::Arc<_> = std::sync::Arc::clone(&self.inventories.data);
        let table: &ItemTable = &items.table;
        rolled
            .into_iter()
            .filter_map(|s| format.loot_stack(table, &s.item, s.count, &s.components))
            .collect()
    }
}
