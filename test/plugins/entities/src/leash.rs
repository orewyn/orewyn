//! `tie <who> <to>`, `tie-for <by> <who> <to>` and `any untie <who>`: the leash calls of
//! `host:entities/any`.

use orewyn::cmd::Entity;
use orewyn::prelude::*;

/// Ties each of `who` to the first of `to`, in the name of the first of `by`.
pub fn tie(ctx: &mut Ctx, who: &[Entity], to: &[Entity], by: &[Entity]) -> Result<(), Error> {
    let Some(to) = to.first() else {
        return Ok(());
    };
    let by = by.first().map(|b| b.uuid);
    who.iter()
        .try_for_each(|one| ctx.set_leash_any(one.uuid, to.uuid, by))
}
