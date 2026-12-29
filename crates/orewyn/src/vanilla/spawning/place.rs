//! One block position that the cycle looks at.

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::{Cycle, SpawnView};

use super::VanillaSpawning;
use super::data::{Block, CONDUCTOR, Kind, LAVA, WATER};
use super::kinds::Placement;
use super::light::Dimension;
use crate::vanilla::worldgen::math::java::d2i;

#[derive(Clone, Copy)]
pub(super) struct Place<'a> {
    pub spawning: &'a VanillaSpawning,
    pub view: &'a dyn SpawnView,
    pub cycle: &'a Cycle<'a>,
    pub pos: [i32; 3],
    /// Asked for a spawner, which needs no ground to spawn on.
    pub spawner: bool,
}

impl Place<'_> {
    fn at(&self, dy: i32) -> Self {
        let [x, y, z] = self.pos;
        Self {
            pos: [x, y.saturating_add(dy), z],
            ..*self
        }
    }

    pub(super) fn below(&self) -> Self {
        self.at(-1)
    }

    pub(super) fn above(&self) -> Self {
        self.at(1)
    }

    /// The block; air where there is none.
    pub(super) fn block(&self) -> Block {
        let data = &self.spawning.data;
        data.block(self.view.state(self.pos).unwrap_or_default())
    }

    pub(super) fn name(&self) -> Option<&str> {
        let state = self.view.state(self.pos)?;
        self.spawning.blocks.block_name(state)
    }

    pub(super) fn named(&self, name: &str) -> bool {
        self.name() == Some(name)
    }

    pub(super) fn tagged(&self, tag: &str) -> bool {
        let tags = &self.spawning.data.block_tags;
        let members = tags.get(tag);
        self.name()
            .is_some_and(|n| members.is_some_and(|m| m.contains(n)))
    }

    pub(super) fn conductor(&self) -> bool {
        self.block().flags & CONDUCTOR != 0
    }

    pub(super) fn in_biomes(&self, tag: &str) -> bool {
        let members = self.spawning.data.biome_tags.get(tag);
        self.view
            .biome(self.pos)
            .is_some_and(|b| members.is_some_and(|m| m.contains(&b)))
    }

    /// `(sky, block)` light; full sky where no light is kept.
    pub(super) fn light(&self) -> (u8, u8) {
        self.view.light(self.pos).unwrap_or((15, 0))
    }

    /// The brightness with the sky dimmed by the time of day.
    pub(super) fn raw_light(&self) -> u8 {
        self.dimmed_light(self.view.sky_darken())
    }

    /// The brightness as monsters weigh it: a thunderstorm dims the sky as far as night does, only
    /// for whether it is dark enough for monsters.
    pub(super) fn monster_light(&self) -> u8 {
        const THUNDER_DARKEN: u8 = 10;
        if self.view.thundering() {
            self.dimmed_light(THUNDER_DARKEN)
        } else {
            self.raw_light()
        }
    }

    fn dimmed_light(&self, darken: u8) -> u8 {
        let (sky, block) = self.light();
        sky.saturating_sub(darken).max(block)
    }

    pub(super) fn raw_light_at_noon(&self) -> u8 {
        let (sky, block) = self.light();
        sky.max(block)
    }

    pub(super) fn dimension(&self) -> Dimension {
        self.spawning.data.light.dimension(self.view)
    }

    pub(super) fn sea_level(&self) -> i32 {
        self.dimension().sea_level
    }

    pub(super) fn slime_chance(&self) -> f32 {
        self.spawning.data.light.slime_chance(self.cycle.day_time)
    }

    pub(super) fn player_within(&self, blocks: f64) -> bool {
        let centre = self.pos.map(|c| f64::from(c) + 0.5);
        let players = self.cycle.players;
        players
            .iter()
            .any(|p| distance_sq((*p).into(), centre) < blocks * blocks)
    }

    /// Whether the placement type of the mob allows the position.
    pub(super) fn holds(&self, kind: &Kind) -> bool {
        let [x, _, z] = self.pos.map(f64::from);
        if kind.traits.placement != Placement::Anywhere && !self.cycle.border.contains(x, z, 0.0) {
            return false;
        }
        match kind.traits.placement {
            Placement::Anywhere => true,
            Placement::Water => self.block().flags & WATER != 0 && !self.above().conductor(),
            Placement::Lava => self.block().flags & LAVA != 0,
            Placement::Ground => {
                self.below().block().on & kind.bit != 0
                    && self.block().inside & kind.bit != 0
                    && self.above().block().inside & kind.bit != 0
            }
        }
    }

    /// Whether the block here is a full cube, which no mob walks through.
    pub(super) fn full_cube(&self) -> bool {
        let Some(state) = self.view.state(self.pos) else {
            return false;
        };
        let full = |b: &Aabb| {
            <[f64; 3]>::from(b.min).iter().all(|&v| v <= 0.0)
                && <[f64; 3]>::from(b.max).iter().all(|&v| v >= 1.0)
        };
        matches!(self.spawning.physics.boxes(state), [b] if full(b))
    }

    /// Whether the border or a block is in the way of a body of `kind` with its feet at `feet`.
    pub(super) fn collides(&self, kind: &Kind, feet: [f64; 3]) -> bool {
        let body = Aabb::of_entity(feet.into(), kind.width, kind.height);
        !self.clear(&body, true)
    }

    /// Whether a body of `kind` with its feet at `feet` overlaps no block, no other body and,
    /// for one that needs it, no liquid.
    pub(super) fn fits(&self, kind: &Kind, feet: [f64; 3]) -> bool {
        let body = Aabb::of_entity(feet.into(), kind.width, kind.height);
        if self.cycle.bodies.iter().any(|b| b.intersects(&body)) {
            return false;
        }
        self.clear(&body, kind.traits.liquid)
    }

    fn clear(&self, body: &Aabb, liquid_allowed: bool) -> bool {
        let low = <[f64; 3]>::from(body.min).map(|c| d2i(c.floor()));
        let high = <[f64; 3]>::from(body.max).map(|c| d2i(c.ceil()));
        // A shape may reach above its block, such as a fence: look one lower.
        let blocks = (low[1] - 1..high[1]).flat_map(move |y| {
            (low[0]..high[0]).flat_map(move |x| (low[2]..high[2]).map(move |z| [x, y, z]))
        });
        blocks
            .into_iter()
            .all(|pos| self.clear_of(pos, body, liquid_allowed))
    }

    fn clear_of(&self, pos: [i32; 3], body: &Aabb, liquid_allowed: bool) -> bool {
        let Some(state) = self.view.state(pos) else {
            return true;
        };
        let block = self.spawning.data.block(state);
        let inside = |y: i32| f64::from(y) < body.max.y && f64::from(y) + 1.0 > body.min.y;
        if !liquid_allowed && block.flags & (WATER | LAVA) != 0 && inside(pos[1]) {
            return false;
        }
        let origin = pos.map(f64::from);
        let shapes = self.spawning.physics.boxes(state);
        !shapes
            .iter()
            .any(|shape| shape.moved(origin.into()).intersects(body))
    }
}

pub(super) fn distance_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3)
        .map(|i| {
            let d = a.get(i).copied().unwrap_or_default() - b.get(i).copied().unwrap_or_default();
            d * d
        })
        .sum()
}
