//! Turns a player where it is, by angles or towards a point or an entity.

/// One angle of a turn, in degrees. A plain `f32` replaces the angle.
// closed: an angle is replaced or added to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Angle {
    /// The angle that the player gets.
    To(f32),
    /// What is added to the angle that the player has, as `~` in `/rotate`.
    By(f32),
}

impl From<f32> for Angle {
    fn from(degrees: f32) -> Self {
        Self::To(degrees)
    }
}

/// The part of a player or an entity that a look starts or ends at.
// closed: the two anchors that the client has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The position.
    Feet,
    /// The eyes.
    Eyes,
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::ToString;

    use super::{Anchor, Angle};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::clients::manage;
    use crate::{Uuid, Vec3};

    impl Ctx {
        /// Turns a player to a yaw and a pitch. It does not move the player: its
        /// position, velocity and vehicle stay, and no
        /// [`PlayerTeleport`](crate::events::PlayerTeleport) is raised. The pitch stays
        /// within -90 and 90. The change applies after this tick's calls.
        ///
        /// ```
        /// use orewyn::clients::Angle;
        /// use orewyn::prelude::*;
        ///
        /// fn quarter_turn(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
        ///     ctx.turn(player, Angle::By(90.0), 0.0)
        /// }
        /// # let _ = quarter_turn;
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale or an angle is not finite.
        pub fn turn(
            &mut self,
            player: PlayerHandle,
            yaw: impl Into<Angle>,
            pitch: impl Into<Angle>,
        ) -> Result<(), Error> {
            let parts = |angle| match angle {
                Angle::To(degrees) => (degrees, false),
                Angle::By(degrees) => (degrees, true),
            };
            let (yaw, add_yaw) = parts(yaw.into());
            let (pitch, add_pitch) = parts(pitch.into());
            Ok(manage::turn(
                player.to_wit(),
                yaw,
                add_yaw,
                pitch,
                add_pitch,
            )?)
        }

        /// Turns a player to look at a point of its world, from its feet or its eyes.
        /// The client works out the angles from where it is, so the look is right for a
        /// player who moves. As [`Self::turn`], it moves nothing.
        ///
        /// ```
        /// use orewyn::clients::Anchor;
        /// use orewyn::prelude::*;
        ///
        /// fn show_goal(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
        ///     ctx.look_at(player, Anchor::Eyes, [0.5, 70.0, 0.5])
        /// }
        /// # let _ = show_goal;
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale or a coordinate is not finite or too large.
        pub fn look_at(
            &mut self,
            player: PlayerHandle,
            from: Anchor,
            at: impl Into<Vec3>,
        ) -> Result<(), Error> {
            let Vec3 { x, y, z } = at.into();
            let from_eyes = from == Anchor::Eyes;
            Ok(manage::look_at(player.to_wit(), from_eyes, x, y, z)?)
        }

        /// As [`Self::look_at`], at the player or entity with `uuid`. Nothing happens
        /// when nobody in the player's world has the UUID by the end of the tick.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn look_at_entity(
            &mut self,
            player: PlayerHandle,
            from: Anchor,
            uuid: Uuid,
            to: Anchor,
        ) -> Result<(), Error> {
            Ok(manage::look_at_entity(
                player.to_wit(),
                from == Anchor::Eyes,
                &uuid.to_string(),
                to == Anchor::Eyes,
            )?)
        }
    }
}
