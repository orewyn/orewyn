//! The swing of the arm of any player or living entity (`host:entities/any`).

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::Hand;
use crate::world::host::entities::any;
use alloc::string::ToString;

/// How an arm moves in a swing, as the animations of `/swing`.
// closed: vanilla's three swing animations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingAnimation {
    /// The arm does not move.
    None,
    /// The swing of a hit, which `/swing` uses when it names none.
    Whack,
    /// The thrust of a spear.
    Stab,
}

impl SwingAnimation {
    fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Whack => "whack",
            Self::Stab => "stab",
        }
    }
}

impl Ctx {
    /// Swings the arm of a player or a living entity, an armour stand too, at the end of
    /// the tick, as `/swing` does. `duration` is in ticks, at least 1. An item that names
    /// no swing takes 6. Those who see the entity get the swing, and so does a player of
    /// their own.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn wave(ctx: &mut Ctx, targets: &[Entity]) -> Result<(), Error> {
    ///     for target in targets {
    ///         ctx.play_swing_any(target.uuid, Hand::Main, SwingAnimation::Whack, 6)?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = wave;
    /// ```
    ///
    /// # Errors
    ///
    /// When `duration` is 0 or above `i32::MAX`.
    pub fn play_swing_any(
        &mut self,
        uuid: Uuid,
        hand: Hand,
        animation: SwingAnimation,
        duration: u32,
    ) -> Result<(), Error> {
        let off_hand = hand == Hand::Off;
        let uuid = uuid.to_string();
        Ok(any::swing(&uuid, off_hand, animation.name(), duration)?)
    }
}
