//! Where a player looks.

use orewyn::cmd::Entity;
use orewyn::clients::{Anchor, Angle};
use orewyn::prelude::*;

/// `<yaw> <pitch>`, each a number, or `~` and what to add.
pub(crate) fn turn(ctx: &mut Ctx, who: &[PlayerHandle], angles: &str) -> Result<(), Error> {
    let bad = || Error::new("two angles");
    let parse = |word: &str| {
        let (add, number) = word.strip_prefix('~').map_or((false, word), |n| (true, n));
        let number: f32 = number.parse().ok().ok_or_else(bad)?;
        Ok::<_, Error>(if add {
            Angle::By(number)
        } else {
            Angle::To(number)
        })
    };
    let (yaw, pitch) = angles.split_once(' ').ok_or_else(bad)?;
    let (yaw, pitch) = (parse(yaw)?, parse(pitch)?);
    who.iter().try_for_each(|&p| ctx.turn(p, yaw, pitch))
}

fn anchor(word: &str) -> Anchor {
    if word == "feet" {
        Anchor::Feet
    } else {
        Anchor::Eyes
    }
}

pub(crate) fn face(
    ctx: &mut Ctx,
    who: &[PlayerHandle],
    from: &str,
    at: Vec3,
) -> Result<(), Error> {
    who.iter()
        .try_for_each(|&p| ctx.look_at(p, anchor(from), at))
}

pub(crate) fn face_entity(
    ctx: &mut Ctx,
    who: &[PlayerHandle],
    from: &str,
    target: &Entity,
    to: &str,
) -> Result<(), Error> {
    who.iter()
        .try_for_each(|&p| ctx.look_at_entity(p, anchor(from), target.uuid, anchor(to)))
}
