//! Whether a mob may appear where the spawner of a plugin puts it.

use orewyn_shared::world::Vec3;
use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::Cycle;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::table::Tables;
use crate::kernel::region::Position;
use crate::kernel::tick::State;
use crate::model::{Difficulty, GameMode};

/// What of a world outside its chunks the spawn rules ask about.
pub(crate) struct Surroundings {
    pub(crate) world: String,
    tick: u64,
    day_time: u64,
    pub(crate) peaceful: bool,
    border: Bounds,
    /// The blocks of the players who are alive and no spectators.
    pub(crate) players: Vec<[f64; 3]>,
    /// The bodies of the players, and of the mobs that the call spawned.
    pub(crate) bodies: Vec<Aabb>,
}

/// The room that an entity takes up, for one that has a body.
pub(crate) fn body_of(e: &crate::kernel::entities::table::Entity) -> Option<Aabb> {
    let natural = e.natural.map(|n| (n.width, n.height));
    let size = natural.or_else(|| {
        let body = e.living.as_ref()?;
        Some((body.build.width.into(), body.build.heights[0].into()))
    });
    size.map(|(width, height)| Aabb::of_entity(e.position.into(), width, height))
}

impl State {
    pub(crate) fn spawn_surroundings(&mut self, world: &str) -> Surroundings {
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let day_time = self.time_of(world).day;
        let border = self.border_of(world).bounds();
        let players: Vec<[f64; 3]> = self
            .members
            .iter()
            // The dead and spectators are in nobody's way.
            .filter(|(p, w)| {
                let mode = self.worlds.with_row(**p, |c| c.mode);
                *w == world && mode != Some(GameMode::Spectator) && !self.deaths.is_dead(**p)
            })
            .filter_map(|(p, _)| self.activity.positions.get(p).map(Position::block))
            .collect();
        let (width, height) = (0.6, 1.8);
        let bodies = players
            .iter()
            .map(|&p| Aabb::of_entity(p.into(), width, height))
            .collect();
        Surroundings {
            world: world.to_owned(),
            tick: self.tick,
            day_time,
            peaceful,
            border,
            players,
            bodies,
        }
    }
}

/// Whether a mob of `kind` may appear at `feet`, by the rules of its type, or by the light
/// limits of `light` (blocks, then sky) in place of those of its type.
pub(crate) fn may_appear(
    view: &WorldChunks,
    around: &Surroundings,
    entities: &mut Tables,
    kind: &str,
    feet: [f64; 3],
    light: Option<[(u8, u8); 2]>,
) -> bool {
    let Some(spawning) = &view.providers.spawning else {
        return false;
    };
    if around.peaceful && spawning.monster(kind) {
        return false;
    }
    #[allow(clippy::cast_possible_truncation, reason = "a position is in range")]
    let block = feet.map(|c| c.floor() as i32);
    if let Some([(low, high), (sky_low, sky_high)]) = light {
        let (sky, lit) = view.light(block).unwrap_or((15, 0));
        let sky = sky.saturating_sub(view.sky_darken());
        if !(low..=high).contains(&lit) || !(sky_low..=sky_high).contains(&sky) {
            return false;
        }
    }
    let Surroundings {
        world,
        players,
        bodies,
        ..
    } = around;
    // The rules ask only which bodies the new one touches.
    let [width, height] = spawning.size(kind).unwrap_or_default();
    let new = Aabb::of_entity(feet.into(), width, height);
    let near = entities.close(world, &new).into_iter();
    let others = near.filter_map(|id| body_of(entities.get(&id)?));
    let bodies: Vec<Aabb> = bodies.iter().copied().chain(others).collect();
    let standing: Vec<Vec3> = players.iter().map(|&p| p.into()).collect();
    let cycle = Cycle {
        seed: view.seed(),
        tick: around.tick,
        day_time: around.day_time,
        players: &standing,
        mobs: &[],
        rules: &[],
        bodies: &bodies,
        chunks: &[],
        spawn_point: None,
        border: around.border,
        monsters: true,
    };
    spawning.spawner_allows(view, &cycle, kind, feet.into(), light.is_some())
}

/// The entities of type `kind` whose box reaches into `area`.
pub(crate) fn count_in(
    view: &WorldChunks,
    entities: &mut Tables,
    world: &str,
    kind: &str,
    area: &Aabb,
) -> i32 {
    let size = view.providers.spawning.as_ref();
    let size = size.and_then(|s| s.size(kind));
    let [width, height] = size.unwrap_or_default();
    let near = entities.close(world, area).into_iter();
    let found = near.filter_map(|id| entities.get(&id)).filter(|e| {
        e.kind.info().is_some_and(|i| i.name == kind)
            && area.intersects(&Aabb::of_entity(e.position.into(), width, height))
    });
    i32::try_from(found.count()).unwrap_or(i32::MAX)
}
