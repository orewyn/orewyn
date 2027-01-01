//! What the test does with the area effect clouds of lingering potions.

use alloc::format;

use orewyn::prelude::*;

const AT: [f64; 3] = [0.5, 63.0, 0.5];

/// Says what is read of each cloud.
pub(crate) fn list(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    for cloud in ctx.effect_clouds(world, AT, 8.0)? {
        let lasting = cloud.ticks_left.is_some_and(|t| t > 0 && t <= 610);
        let line = format!(
            "cloud radius_above_2={} lasting={lasting} breath={}",
            cloud.radius > 2.0,
            cloud.dragon_breath
        );
        ctx.tell(player, &line)?;
    }
    ctx.tell(player, "listed")
}

/// Sets the radius of every cloud, and says whether one above vanilla's most is refused.
pub(crate) fn resize(ctx: &mut Ctx, player: PlayerHandle, radius: f32) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let mut refused = false;
    for cloud in ctx.effect_clouds(world, AT, 8.0)? {
        refused = ctx.set_cloud_radius(world, &cloud, 33.0).is_err();
        ctx.set_cloud_radius(world, &cloud, radius)?;
    }
    ctx.tell(player, &format!("resized, refused {refused}"))
}
