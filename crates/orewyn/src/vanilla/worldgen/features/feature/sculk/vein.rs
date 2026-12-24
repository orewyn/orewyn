//! The sculk vein: its two `MultifaceSpreader`s, `regrow` and `onDischarged`.

use super::Blocks;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::feature::multiface::spread::{has_face, placement_state};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::survive::water_source;

/// Where one spread step tries to put a face, in `SpreadType` order.
#[derive(Clone, Copy)]
pub(super) enum Spreader {
    /// `veinSpreader`: the same position, the same plane, around the corner.
    Vein,
    /// `sameSpaceSpreader`: the same position only.
    SameSpace,
}

impl Blocks {
    fn is(region: &Region, state: State, block: State) -> bool {
        let registry = &region.shared.registry;
        registry.block_index(state) == registry.block_index(block)
    }

    pub(super) fn is_vein(&self, region: &Region, state: State) -> bool {
        Self::is(region, state, self.vein)
    }

    pub(super) fn is_sculk(&self, region: &Region, state: State) -> bool {
        Self::is(region, state, self.sculk)
    }

    /// Whether the block is a `SculkBehaviour` of its own.
    pub(super) fn is_behaviour(&self, region: &Region, state: State) -> bool {
        self.is_sculk(region, state) || self.is_vein(region, state)
    }

    /// The vein spreader's `stateCanBeReplaced` and `isValidStateForPlacement`.
    fn can_spread_into(&self, region: &Region, source: [i32; 3], at: [i32; 3], face: Dir) -> bool {
        let [x, y, z] = face.from(at);
        let against = region.shared.registry.name(region.get(x, y, z));
        if matches!(
            against,
            "minecraft:sculk" | "minecraft:sculk_catalyst" | "minecraft:moving_piston"
        ) {
            return false;
        }
        let distance: i32 = (0..3).map(|i| (source[i] - at[i]).abs()).sum();
        if distance == 2 && region.is_sturdy(face.opposite().from(source), face) {
            return false;
        }
        let old = region.get(at[0], at[1], at[2]);
        let registry = &region.shared.registry;
        let water = water_source(region, old);
        if (registry.has(old, flag::FLUID) && !water)
            || region
                .shared
                .blocks
                .contains("minecraft:fire", registry.name(old))
        {
            return false;
        }
        let replaceable = registry.has(old, flag::REPLACEABLE)
            || registry.has(old, flag::AIR)
            || self.is_vein(region, old)
            || (registry.name(old) == "minecraft:water" && water);
        replaceable
            && !(self.is_vein(region, old) && has_face(region, old, face))
            && region.can_attach(at, face)
    }

    /// `spreadFromFaceTowardDirection`: whether a face was placed.
    fn spread_toward(
        &self,
        ctx: &mut Ctx,
        spreader: Spreader,
        (state, pos): (State, [i32; 3]),
        (from, towards): (Dir, Dir),
    ) -> bool {
        let region = &*ctx.region;
        let valid_source = !self.is_vein(region, state)
            || (has_face(region, state, from) && !has_face(region, state, towards));
        if from == towards || from == towards.opposite() || !valid_source {
            return false;
        }
        let beside = towards.from(pos);
        let choices = [
            (pos, towards),
            (beside, from),
            (from.from(beside), towards.opposite()),
        ];
        let count = match spreader {
            Spreader::Vein => 3,
            Spreader::SameSpace => 1,
        };
        let Some(&(at, on)) = choices
            .iter()
            .take(count)
            .find(|&&(at, on)| self.can_spread_into(ctx.region, pos, at, on))
        else {
            return false;
        };
        let Some(placed) = placement_state(ctx.region, self.vein, at, on) else {
            return false;
        };
        ctx.region.mark(at[0], at[1], at[2]);
        ctx.region.set(at[0], at[1], at[2], placed)
    }

    /// `spreadAll`: from every face the block has, towards every direction; true if any face
    /// was placed.
    pub(super) fn spread_all(
        &self,
        ctx: &mut Ctx,
        spreader: Spreader,
        state: State,
        pos: [i32; 3],
    ) -> bool {
        let mut spread = false;
        for from in Dir::ALL {
            if self.is_vein(ctx.region, state) && !has_face(ctx.region, state, from) {
                continue;
            }
            for towards in Dir::ALL {
                spread |= self.spread_toward(ctx, spreader, (state, pos), (from, towards));
            }
        }
        spread
    }

    /// `SculkVeinBlock.regrow`: a vein with the remembered faces that still hold.
    pub(super) fn regrow(
        &self,
        ctx: &mut Ctx,
        pos: [i32; 3],
        existing: State,
        faces: &[Dir],
    ) -> bool {
        let registry = &ctx.region.shared.registry;
        let mut state = self.vein;
        let mut any = false;
        for &face in faces {
            if ctx.region.can_attach(pos, face) {
                state = registry.with(state, face.name(), "true");
                any = true;
            }
        }
        if !any {
            return false;
        }
        if registry.has(existing, flag::FLUID) {
            state = registry.with(state, "waterlogged", "true");
        }
        ctx.region.set(pos[0], pos[1], pos[2], state);
        true
    }

    /// `SculkVeinBlock.onDischarged`: drops the faces that now lie on sculk.
    pub(super) fn discharge_vein(&self, ctx: &mut Ctx, mut state: State, pos: [i32; 3]) {
        if !self.is_vein(ctx.region, state) {
            return;
        }
        for dir in Dir::ALL {
            let [x, y, z] = dir.from(pos);
            let support = ctx.region.get(x, y, z);
            if has_face(ctx.region, state, dir) && self.is_sculk(ctx.region, support) {
                state = ctx.region.shared.registry.with(state, dir.name(), "false");
            }
        }
        if !Dir::ALL.iter().any(|&d| has_face(ctx.region, state, d)) {
            let wet = ctx.region.has(pos[0], pos[1], pos[2], flag::FLUID);
            state = if wet { self.water } else { 0 };
        }
        ctx.region.set(pos[0], pos[1], pos[2], state);
    }
}
