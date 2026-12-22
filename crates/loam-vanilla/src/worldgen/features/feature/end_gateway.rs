//! `end_gateway`: the gateway block in its bedrock frame.
//!
//! ponytail: the region holds no block entities, so the config's `exit` and `exact` are not
//! written to the gateway. Upgrade path: give `ChunkData` block entities and add the
//! `TheEndGatewayBlockEntity` exit data here.

use super::Ctx;

/// `EndGatewayFeature.place`.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let registry = &ctx.region.shared.registry;
    let (Some(air), Some(bedrock), Some(gateway)) = (
        registry.default_state("minecraft:air"),
        registry.default_state("minecraft:bedrock"),
        registry.default_state("minecraft:end_gateway"),
    ) else {
        return false;
    };
    let [x, y, z] = origin;
    for dz in -1..=1 {
        for dy in -2..=2i32 {
            for dx in -1..=1 {
                let end = dy.abs() == 2;
                let state = if (dx, dy, dz) == (0, 0, 0) {
                    gateway
                } else if dy != 0 && (dx == 0 || dz == 0) && (!end || (dx == 0 && dz == 0)) {
                    bedrock
                } else {
                    air
                };
                ctx.region.set(x + dx, y + dy, z + dz, state);
            }
        }
    }
    true
}
