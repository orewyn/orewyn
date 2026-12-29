//! What the bobber meets and hangs on.

use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::physics::{Aabb, Physics};

use super::super::Flight;
use super::super::step::Blocks;
use super::flight::SIZE;
use super::{Bobber, Phase, border};
use crate::kernel::minecart::{HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Hooked, MetadataValue};

/// The entity data index of what the bobber hangs on.
const HOOKED: u8 = 8;

impl State {
    /// Whether the player is still in the way that the bobber is about to fly.
    pub(super) fn in_reach_of_owner(
        &self,
        player: EntityId,
        world: &str,
        at: [f64; 3],
        velocity: [f64; 3],
    ) -> bool {
        let way = Aabb::of_entity(at, SIZE, SIZE)
            .expanded(velocity)
            .shrunk(-1.0);
        let owner = self.player_box(world, player);
        owner.is_some_and(|owner| way.intersects(&owner))
    }

    /// What a flying bobber meets on its way: an entity to hang on, or a block.
    pub(super) fn hook(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
        (physics, bounds): (&dyn Physics, &Bounds),
        velocity: &mut [f64; 3],
    ) {
        let Some(from) = self.entities.all.get(&bobber.entity).map(|e| e.position) else {
            return;
        };
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let mut to = [0, 1, 2].map(|a| from[a] + velocity[a]);
        let clipped = physics.clip(&Blocks(chunks), from, to);
        to = clipped.unwrap_or(to);
        // A block before the border is met first.
        let left = border::cut(bounds, from, to);
        to = left.unwrap_or(to);
        // Around the way, as far as the box of a target grows.
        let way = Aabb::of_entity(from, 0.0, 0.0)
            .expanded([0, 1, 2].map(|a| to[a] - from[a]))
            .shrunk(-1.0);
        let targets = self.hookable(player, world, bobber, &way);
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let mut flight = Flight::thrown(from, *velocity);
        flight.ticks = bobber.ticks;
        let boxes: Vec<Aabb> = targets.iter().map(|t| t.1).collect();
        let met = flight.entity_on_way(&Blocks(chunks), physics, from, to, &boxes);
        if let Some(&(target, _)) = met.and_then(|(_, i)| targets.get(i)) {
            if self.ask_hook(player, world, bobber, target) {
                bobber.phase = Phase::Hooked(target);
                self.show_hooked(bobber, Some(target));
            }
            *velocity = [0.0; 3];
        } else if left.is_some() {
            *velocity = border::bounced(*velocity);
        } else if let Some(point) = clipped {
            // Vanilla keeps the way, cut to the square of the distance to the block.
            let far: f64 = point.iter().zip(from).map(|(a, b)| (a - b).powi(2)).sum();
            let speed = velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
            if speed > 0.0 {
                *velocity = velocity.map(|v| v / speed * far);
            }
        }
    }

    /// The players, mobs, items and carts that a bobber can hang on, with their boxes. Its
    /// own player, and the cart they sit in, are ones only after the bobber has been clear
    /// of them.
    fn hookable(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &Bobber,
        way: &Aabb,
    ) -> Vec<(EntityId, Aabb)> {
        let near = self.entities.all.near(world, way);
        let own = self.entities.riding.vehicle_of(player);
        let own = own.filter(|_| !bobber.left_owner);
        let carts = self.known_carts(world).into_iter().filter_map(|(id, at)| {
            let met = !bobber.passed.contains(&id) && own != Some(id);
            met.then(|| (id, Aabb::of_entity(at, WIDTH, HEIGHT)))
        });
        let players = self.players.values().filter_map(|&p| {
            (p != player || bobber.left_owner).then_some(())?;
            (!bobber.passed.contains(&p)).then_some(())?;
            Some((p, self.player_box(world, p)?))
        });
        let others = near.into_iter().filter_map(|id| {
            let e = self.entities.all.get(&id)?;
            let (width, height) = match (&e.living, &e.loose) {
                (Some(mob), _) => {
                    let [height, ..] = mob.build.heights;
                    (f64::from(mob.build.width), f64::from(height))
                }
                (_, Some(loose)) if loose.item().is_some() => (SIZE, SIZE),
                _ => return None,
            };
            let met = !bobber.passed.contains(&id);
            met.then(|| (id, Aabb::of_entity(e.position, width, height)))
        });
        players.chain(others).chain(carts).collect()
    }

    /// Where a bobber that hangs on `target` is: four fifths of the way up.
    pub(super) fn hang(&self, world: &str, target: EntityId) -> Option<[f64; 3]> {
        if let Some(body) = self.player_box(world, target) {
            let [x, _, z] = [0, 1, 2].map(|a| f64::midpoint(body.min[a], body.max[a]));
            return Some([x, body.min[1] + (body.max[1] - body.min[1]) * 0.8, z]);
        }
        if let Some((of, [x, y, z])) = self.cart_of_target(target) {
            return (of == world).then_some([x, y + HEIGHT * 0.8, z]);
        }
        let e = self
            .entities
            .all
            .get(&target)
            .filter(|e| e.world() == world)?;
        let height = e
            .living
            .as_ref()
            .map_or(SIZE, |m| f64::from(m.build.heights[0]));
        let [x, y, z] = e.position;
        Some([x, y + height * 0.8, z])
    }

    /// The world and place of the minecart that clients know as `target`.
    fn cart_of_target(&self, target: EntityId) -> Option<(String, [f64; 3])> {
        let (world, number) = self.tracking.cart_world(target)?;
        let at = self.chunks.get(&world)?.carts.get(number)?.position;
        Some((world, at))
    }

    /// Tells the clients what the bobber hangs on.
    pub(super) fn show_hooked(&mut self, bobber: &Bobber, target: Option<EntityId>) {
        let hooked = target.map(|t| self.uuid_of(t).map_or(Hooked::Object(t.0), Hooked::Player));
        if let Some(e) = self.entities.all.get_mut(&bobber.entity) {
            e.describe(vec![(HOOKED, MetadataValue::Hooked(hooked))]);
        }
    }
}
