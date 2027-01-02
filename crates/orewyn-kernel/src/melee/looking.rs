//! What a player looks at, as vanilla's `looking_at` predicate finds it: the first entity on
//! the view, when no block hides its eyes.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::boat;
use crate::kernel::entities::{Entity, living_eyes, target_size};
use crate::kernel::events::wire::HitTarget;
use crate::kernel::minecart::{HEIGHT, WIDTH};
use crate::kernel::projectiles::Blocks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How far vanilla looks, in blocks.
const SIGHT: f64 = 100.0;
/// The eyes of what has none of its own, as a share of its height, as vanilla has it.
const EYES: f64 = 0.85;

/// What a view can meet: its box and how high its eyes are over the floor of the box.
type Seen = (EntityId, Aabb, f64);

impl State {
    /// The type of the entity that the player looks at.
    pub(super) fn seen_through(&mut self, player: EntityId) -> Option<String> {
        let world = self.members.get(&player)?.clone();
        let (at, _, eye) = self.box_of(player)?;
        let from = [at.x, at.y + eye, at.z];
        let (yaw, pitch) = (
            f64::from(at.yaw).to_radians(),
            f64::from(at.pitch).to_radians(),
        );
        let [x, y, z] = from;
        let to = [
            x - SIGHT * yaw.sin() * pitch.cos(),
            y - SIGHT * pitch.sin(),
            z + SIGHT * yaw.cos() * pitch.cos(),
        ];
        let (id, eyes) = first(self.in_sight(&world, player, (from, to)), from, to)?;
        if self.hidden(&world, from, eyes) {
            return None;
        }
        Some(match self.target_in(&world, id.0)? {
            HitTarget::Player(_) => "player".to_owned(),
            HitTarget::Entity(entity) => entity.kind,
        })
    }

    /// Whether a block shape is on the way, by the physics that the chunks of the world have,
    /// also in a world that does not check the moves of its players.
    fn hidden(&self, world: &str, from: [f64; 3], to: [f64; 3]) -> bool {
        self.chunks.get(world).is_some_and(|chunks| {
            let physics = chunks.providers.physics.as_ref();
            physics.is_some_and(|p| p.clip(&Blocks(chunks), from.into(), to.into()).is_some())
        })
    }

    /// The players and entities of `world` that the view of `player` can meet.
    ///
    /// `ponytail:` every player, cart, boat and crystal of the world, and the ender dragon as
    /// one box instead of its parts. Upgrade path: a grid for those that are no entity of the
    /// table.
    fn in_sight(
        &mut self,
        world: &str,
        player: EntityId,
        (from, to): ([f64; 3], [f64; 3]),
    ) -> Vec<Seen> {
        let way = Aabb {
            min: std::array::from_fn::<_, 3, _>(|a| from[a].min(to[a])).into(),
            max: std::array::from_fn::<_, 3, _>(|a| from[a].max(to[a])).into(),
        };
        let near = self.entities.all.close(world, &way);
        let players = self.players.values().filter_map(|&other| {
            let body = self.player_box(world, other)?;
            let (.., eyes) = self.box_of(other)?;
            (other != player).then_some((other, body, eyes))
        });
        let entities = near.into_iter().filter_map(|id| {
            let (body, eyes) = shape(self.entities.all.get(&id)?)?;
            Some((id, body, eyes))
        });
        let carts = self.known_carts(world).into_iter().map(|(id, at)| {
            let body = Aabb::of_entity(at.into(), WIDTH, HEIGHT);
            (id, body, HEIGHT * EYES)
        });
        let boats = self.known_boats(world).into_iter().map(|(id, at)| {
            let body = Aabb::of_entity(at.into(), boat::WIDTH, boat::HEIGHT);
            (id, body, boat::HEIGHT * EYES)
        });
        let crystals = self.crystal_boxes(world).map(|(id, body)| {
            let eyes = (body.max.y - body.min.y) * EYES;
            (id, body, eyes)
        });
        players
            .chain(entities)
            .chain(carts)
            .chain(boats)
            .chain(crystals)
            .collect()
    }
}

/// The box of an entity and the height of its eyes in it.
fn shape(entity: &Entity) -> Option<(Aabb, f64)> {
    let kind = entity.kind.info()?.name;
    let (width, height) = target_size(kind, entity)?;
    let eyes = living_eyes(entity).map_or(height * EYES, f64::from);
    let body = entity.opened(Aabb::of_entity(entity.position.into(), width, height));
    Some((body, eyes))
}

/// The first of `all` on the way from `from` to `to`, and where its eyes are.
fn first(all: Vec<Seen>, from: [f64; 3], to: [f64; 3]) -> Option<(EntityId, [f64; 3])> {
    let mut best: Option<(f64, EntityId, [f64; 3])> = None;
    for (id, body, eyes) in all {
        let [low, high] = [body.min, body.max].map(<[f64; 3]>::from);
        let inside = (0..3).all(|a| (low[a]..high[a]).contains(&from[a]));
        let limit = best.map_or(1.0, |(t, ..)| t);
        let hit = if inside {
            Some(0.0)
        } else {
            body.entered(from.into(), to.into(), limit)
        };
        if let Some(t) = hit {
            let middle = |a: usize| f64::midpoint(low[a], high[a]);
            best = Some((t, id, [middle(0), low[1] + eyes, middle(2)]));
        }
    }
    best.map(|(_, id, eyes)| (id, eyes))
}
