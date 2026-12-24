//! `SculkSpreader.ChargeCursor`.

use super::Blocks;
use super::vein::Spreader;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::feature::multiface::spread::has_face;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::shuffle;
use crate::vanilla::worldgen::features::registry::{State, flag};

/// Which `SculkBehaviour` a block has.
#[derive(Clone, Copy, PartialEq)]
enum Behaviour {
    Sculk,
    Vein,
    Default,
}

/// A charge wandering over the sculk.
pub(super) struct Cursor {
    pos: [i32; 3],
    pub(super) charge: i32,
    update_delay: i32,
    decay_delay: i32,
    facings: Option<Vec<Dir>>,
}

/// The 18 neighbours that share a face or an edge, x fastest, then y, then z.
fn neighbour_offsets() -> Vec<[i32; 3]> {
    let mut offsets = Vec::with_capacity(18);
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                if (x == 0 || y == 0 || z == 0) && [x, y, z] != [0, 0, 0] {
                    offsets.push([x, y, z]);
                }
            }
        }
    }
    offsets
}

fn behaviour_of(ctx: &Ctx, blocks: &Blocks, state: State) -> Behaviour {
    if blocks.is_sculk(ctx.region, state) {
        Behaviour::Sculk
    } else if blocks.is_vein(ctx.region, state) {
        Behaviour::Vein
    } else {
        Behaviour::Default
    }
}

impl Cursor {
    pub(super) fn new(pos: [i32; 3], charge: i32) -> Self {
        Self {
            pos,
            charge,
            update_delay: 0,
            decay_delay: 1,
            facings: None,
        }
    }

    fn state(&self, ctx: &Ctx) -> State {
        ctx.region.get(self.pos[0], self.pos[1], self.pos[2])
    }

    /// One step: spread veins, spend charge, move on.
    pub(super) fn update(
        &mut self,
        ctx: &mut Ctx,
        blocks: &Blocks,
        origin: [i32; 3],
        spread_veins: bool,
    ) {
        if self.charge <= 0 {
            return;
        }
        if self.update_delay > 0 {
            self.update_delay -= 1;
            return;
        }
        let mut current = self.state(ctx);
        let mut behaviour = behaviour_of(ctx, blocks, current);
        if spread_veins
            && self.spread_vein(ctx, blocks, behaviour, current)
            && behaviour != Behaviour::Sculk
        {
            current = self.state(ctx);
            behaviour = behaviour_of(ctx, blocks, current);
        }
        self.charge = match behaviour {
            Behaviour::Sculk => blocks.use_on_sculk(ctx, origin, self.pos, self.charge),
            Behaviour::Vein => blocks.use_on_vein(ctx, self.pos, self.charge, spread_veins),
            Behaviour::Default if self.decay_delay > 0 => self.charge,
            Behaviour::Default => 0,
        };
        let discharge = |ctx: &mut Ctx, pos| {
            if behaviour == Behaviour::Vein {
                blocks.discharge_vein(ctx, current, pos);
            }
        };
        if self.charge <= 0 {
            discharge(ctx, self.pos);
            return;
        }
        let Some(next) = self.movement(ctx, blocks, origin) else {
            discharge(ctx, self.pos);
            self.charge = 0;
            return;
        };
        discharge(ctx, self.pos);
        self.pos = next;
        let moved_to = self.state(ctx);
        if blocks.is_behaviour(ctx.region, moved_to) {
            let faces = Dir::ALL.into_iter().filter(|&d| {
                blocks.is_vein(ctx.region, moved_to) && has_face(ctx.region, moved_to, d)
            });
            self.facings = Some(faces.collect());
        }
        self.decay_delay = match behaviour {
            Behaviour::Default => (self.decay_delay - 1).max(0),
            Behaviour::Sculk | Behaviour::Vein => 1,
        };
        self.update_delay = 1;
    }

    /// `attemptSpreadVein`: whether a vein was placed.
    fn spread_vein(
        &self,
        ctx: &mut Ctx,
        blocks: &Blocks,
        behaviour: Behaviour,
        current: State,
    ) -> bool {
        match (behaviour, &self.facings) {
            (Behaviour::Default, None) => {
                blocks.spread_all(ctx, Spreader::SameSpace, current, self.pos)
            }
            (Behaviour::Default, Some(faces)) if !faces.is_empty() => {
                let registry = &ctx.region.shared.registry;
                let water_source =
                    registry.has(current, flag::FLUID_SOURCE) && !registry.has(current, flag::LAVA);
                (registry.has(current, flag::AIR) || water_source)
                    && blocks.regrow(ctx, self.pos, current, faces)
            }
            _ => blocks.spread_all(ctx, Spreader::Vein, current, self.pos),
        }
    }

    /// `getValidMovementPos`: a neighbouring sculk block or vein, preferring one that can
    /// still spread.
    fn movement(&self, ctx: &mut Ctx, blocks: &Blocks, origin: [i32; 3]) -> Option<[i32; 3]> {
        let mut offsets = neighbour_offsets();
        shuffle(&mut offsets, ctx.random);
        let mut found = None;
        for offset in offsets {
            let next = [0, 1, 2].map(|i| self.pos[i] + offset[i]);
            let [dx, dz] = [next[0] - origin[0], next[2] - origin[2]];
            if dx * dx + dz * dz > 144 {
                continue;
            }
            let state = ctx.region.get(next[0], next[1], next[2]);
            if !blocks.is_behaviour(ctx.region, state) || !unobstructed(ctx, self.pos, offset) {
                continue;
            }
            found = Some(next);
            if has_substrate(ctx, blocks, state, next) {
                break;
            }
        }
        found
    }
}

/// `isMovementUnobstructed`: a diagonal step needs one of its two straight paths open.
fn unobstructed(ctx: &Ctx, from: [i32; 3], offset: [i32; 3]) -> bool {
    if offset.iter().map(|o| o.abs()).sum::<i32>() == 1 {
        return true;
    }
    let axes = [
        [Dir::West, Dir::East],
        [Dir::Down, Dir::Up],
        [Dir::North, Dir::South],
    ];
    offset
        .iter()
        .zip(axes)
        .filter(|(o, _)| **o != 0)
        .any(|(o, [negative, positive])| {
            let dir = if *o < 0 { negative } else { positive };
            !ctx.region.is_sturdy(dir.from(from), dir.opposite())
        })
}

/// `hasSubstrateAccess`: a vein with a face on a block sculk can still replace.
fn has_substrate(ctx: &Ctx, blocks: &Blocks, state: State, pos: [i32; 3]) -> bool {
    blocks.is_vein(ctx.region, state)
        && Dir::ALL.into_iter().any(|dir| {
            let [x, y, z] = dir.from(pos);
            let support = ctx.region.get(x, y, z);
            let name = ctx.region.shared.registry.name(support);
            has_face(ctx.region, state, dir)
                && ctx
                    .region
                    .shared
                    .blocks
                    .contains("minecraft:sculk_replaceable", name)
        })
}
