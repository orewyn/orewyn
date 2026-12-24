//! `vines`.

use super::Ctx;
use crate::vanilla::worldgen::features::predicate::Dir;

/// `VinesFeature`: one vine face against the first neighbour that holds it.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let [x, y, z] = origin;
    if !ctx.region.is_air(x, y, z) {
        return false;
    }
    for dir in Dir::ALL {
        if dir == Dir::Down || !ctx.region.can_attach(origin, dir) {
            continue;
        }
        let registry = &ctx.region.shared.registry;
        let Some(vine) = registry.default_state("minecraft:vine") else {
            return false;
        };
        let vine = registry.with(vine, dir.name(), "true");
        ctx.region.set(x, y, z, vine);
        return true;
    }
    false
}
