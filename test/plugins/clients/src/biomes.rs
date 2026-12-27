//! `host:blocks/write.set-biomes`, as `test:blocks` uses it (issue 1744).

use orewyn::prelude::*;

/// Sets the box from (4, 56, 4) to (7, 63, 7) to desert, then asks for a biome that does not
/// exist and for more than a tick takes.
pub(crate) fn desert(ctx: &mut Ctx) -> Result<String, Error> {
    let world = ctx.world("orewyn:world")?;
    let desert = ctx.biome_id("minecraft:desert")?;
    let cells: Vec<_> = (4..8)
        .flat_map(|x| {
            (56..64).flat_map(move |y| (4..8).map(move |z| (BlockPos::new(x, y, z), desert)))
        })
        .collect();
    ctx.set_biomes(world, &cells)?;
    let unknown = ctx
        .set_biomes(world, &[(BlockPos::new(5, 62, 5), BiomeId(u32::MAX - 1))])
        .is_err();
    let many: Vec<_> = core::iter::repeat_n((BlockPos::new(5, 62, 5), desert), 32_768).collect();
    let over = ctx.set_biomes(world, &many).is_err();
    Ok(format!("desert: unknown {unknown}, over the limit {over}"))
}
