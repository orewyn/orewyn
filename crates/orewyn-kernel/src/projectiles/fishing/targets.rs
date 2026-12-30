//! What the bobber meets and hangs on.

use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::physics::{Aabb, Physics};

use super::super::Flight;
use super::super::step::Blocks;
use super::flight::SIZE;
use super::{Bobber, Phase, border};
use crate::kernel::boat;
use crate::kernel::entities::{Entity, kind_size};
use crate::kernel::minecart::{HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Hooked, MetadataValue};

/// The entity data index of what the bobber hangs on.
const HOOKED: u8 = 8;
/// The width and height of a leash knot.
const KNOT: (f64, f64) = (0.375, 0.5);

impl State {
    /// Whether the player is still in the way that the bobber is about to fly.
    pub(super) fn in_reach_of_owner(
        &self,
        player: EntityId,
        world: &str,
        at: [f64; 3],
        velocity: [f64; 3],
    ) -> bool {
        let way = Aabb::of_entity(at.into(), SIZE, SIZE)
            .expanded(velocity.into())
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
        let clipped = physics.clip(&Blocks(chunks), from.into(), to.into());
        to = clipped.map_or(to, Into::into);
        // A block before the border is met first.
        let left = border::cut(bounds, from, to);
        to = left.unwrap_or(to);
        // Around the way, as far as the box of a target grows.
        let way = Aabb::of_entity(from.into(), 0.0, 0.0)
            .expanded([0, 1, 2].map(|a| to[a] - from[a]).into())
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
            let far: f64 = <[f64; 3]>::from(point)
                .iter()
                .zip(from)
                .map(|(a, b)| (a - b).powi(2))
                .sum();
            let speed = velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
            if speed > 0.0 {
                *velocity = velocity.map(|v| v / speed * far);
            }
        }
    }

    /// What vanilla's bobber can hang on, with its boxes: what is pickable, and items. Its
    /// own player, and the cart or boat they sit in, are ones only after the bobber has been
    /// clear of them.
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
        let carts = self.known_carts(world).into_iter();
        let carts = carts.map(|(id, at)| (id, Aabb::of_entity(at.into(), WIDTH, HEIGHT)));
        let things = carts
            .chain(self.boat_boxes(world))
            .chain(self.scenery_boxes(world))
            .filter(|&(id, _)| !bobber.passed.contains(&id) && own != Some(id));
        let players = self.players.values().filter_map(|&p| {
            (p != player || bobber.left_owner).then_some(())?;
            (!bobber.passed.contains(&p)).then_some(())?;
            Some((p, self.player_box(world, p)?))
        });
        let others = near.into_iter().filter_map(|id| {
            let e = self.entities.all.get(&id)?;
            let (width, height) = self.stored_size(id, e)?;
            let met = !bobber.passed.contains(&id);
            met.then(|| (id, Aabb::of_entity(e.position.into(), width, height)))
        });
        players.chain(others).chain(things).collect()
    }

    /// Where a bobber that hangs on `target` is: four fifths of the way up.
    pub(super) fn hang(&self, world: &str, target: EntityId) -> Option<[f64; 3]> {
        if let Some(body) = self.player_box(world, target) {
            let [x, z] = [
                f64::midpoint(body.min.x, body.max.x),
                f64::midpoint(body.min.z, body.max.z),
            ];
            return Some([x, body.min.y + (body.max.y - body.min.y) * 0.8, z]);
        }
        let ([x, y, z], height) = self
            .cart_hang(world, target)
            .or_else(|| self.boat_hang(world, target))
            .or_else(|| self.scenery_hang(world, target))
            .or_else(|| {
                let e = self.entities.all.get(&target)?;
                let height = self
                    .stored_size(target, e)
                    .map_or(SIZE, |(_, height)| height);
                (e.world() == world).then_some((e.position, height))
            })?;
        Some([x, y + height * 0.8, z])
    }

    /// The width and height of a mob, an item, a leash knot or a projectile that vanilla's
    /// bobber hangs on.
    fn stored_size(&self, id: EntityId, e: &Entity) -> Option<(f64, f64)> {
        match (&e.living, &e.loose) {
            (Some(mob), _) => {
                let [height, ..] = mob.build.heights;
                Some((f64::from(mob.build.width), f64::from(height)))
            }
            (_, Some(loose)) if loose.item().is_some() => Some((SIZE, SIZE)),
            _ if self.entities.knots.contains(&id) => Some(KNOT),
            // A shulker bullet, and vanilla's `#redirectable_projectile`. No other thrown
            // thing is pickable, an arrow in flight included.
            //
            // `ponytail:` a data pack that changes the tag is not read. Upgrade path: take
            // the list from the loaded tags.
            _ => match e.kind.info()?.name {
                name @ ("fireball" | "wind_charge" | "breeze_wind_charge" | "shulker_bullet") => {
                    kind_size(name)
                }
                _ => None,
            },
        }
    }

    /// The place and height of the minecart of `world` that clients know as `target`.
    fn cart_hang(&self, world: &str, target: EntityId) -> Option<([f64; 3], f64)> {
        let number = self.tracking.cart_number(world, target.0)?;
        let cart = self.chunks.get(world)?.carts.get(number)?;
        Some((cart.position, HEIGHT))
    }

    /// The place and height of the boat of `world` that clients know as `target`.
    fn boat_hang(&self, world: &str, target: EntityId) -> Option<([f64; 3], f64)> {
        let number = self.tracking.boat_number(world, target.0)?;
        let boat = self.chunks.get(world)?.boats.get(number)?;
        Some((boat.position, boat::HEIGHT))
    }

    /// Tells the clients what the bobber hangs on.
    pub(super) fn show_hooked(&mut self, bobber: &Bobber, target: Option<EntityId>) {
        let hooked = target.map(|t| self.uuid_of(t).map_or(Hooked::Object(t.0), Hooked::Player));
        if let Some(e) = self.entities.all.get_mut(&bobber.entity) {
            e.describe(vec![(HOOKED, MetadataValue::Hooked(hooked))]);
        }
    }
}
