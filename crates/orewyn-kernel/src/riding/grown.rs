//! The mount that a mob is once grown, for a [`State`](crate::kernel::tick::State) and for a
//! call that is lent the mobs.

use orewyn_shared::world::mobs::{Mount, NativeMobs};

use crate::kernel::entities::Entity;

/// How players ride `e` once it is grown, as the provider `mobs` of its world says.
pub(crate) fn grown_mount(e: &Entity, mobs: Option<&dyn NativeMobs>) -> Option<Mount> {
    if e.owner.is_some() || e.steered {
        return None;
    }
    let mut mount = mobs?.mount(e.kind.info()?.name)?;
    if let Some(own) = e.attributes {
        (mount.speed, mount.jump) = (own.speed, own.jump);
    }
    Some(mount)
}
