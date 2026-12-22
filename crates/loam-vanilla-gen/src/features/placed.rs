//! `FeaturePlacer`: runs a placed feature's modifiers and then the feature.

use super::feature::Ctx;
use super::library::PlacedFeature;

/// `FeaturePlacer.place(placedFeature, random, origin, biomeCheck)`: `top` is the name of the
/// feature that the `biome` modifier checks (only for the features of a biome's list).
pub fn place_placed(
    ctx: &mut Ctx,
    placed: &PlacedFeature,
    origin: [i32; 3],
    top: Option<&str>,
) -> bool {
    if placed.modifiers.is_empty() {
        return placed.feature.place(ctx, origin);
    }
    let lib = ctx.lib;
    let biome_ok = |region: &super::region::Region, pos: [i32; 3]| -> bool {
        match top {
            Some(name) => {
                let biome = region.biome(pos[0], pos[1], pos[2]);
                lib.biome_has_feature(&biome, name)
            }
            None => false,
        }
    };
    let mut placed_any = false;
    let mut positions: Vec<[i32; 3]> = vec![origin];
    let mut indices: Vec<usize> = vec![0];
    let mut modified: Vec<[i32; 3]> = Vec::new();
    while let Some(pos) = positions.pop() {
        let index = indices.pop().unwrap_or(0);
        placed.modifiers[index].modify(ctx.region, ctx.random, pos, &biome_ok, &mut modified);
        let next = index + 1;
        if next < placed.modifiers.len() {
            for p in modified.iter().rev() {
                positions.push(*p);
                indices.push(next);
            }
        } else {
            for p in &modified {
                placed_any |= placed.feature.place(ctx, *p);
            }
        }
        modified.clear();
    }
    placed_any
}
