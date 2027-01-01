//! Reeling in.

use crate::kernel::item_flow::Cause;

use super::{Bobber, Phase, between};
use crate::kernel::advancements::item as deed_item;
use crate::kernel::drops::Loose;
use crate::kernel::entity_acts::Decided;
use crate::kernel::events::wire::Change;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Deed, SoundCategory};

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
                mob.velocity = mob.velocity + way.into();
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
}
