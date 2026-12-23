//! The checks, as plain functions over plain data. They know nothing of the
//! host, so `cargo test` runs them natively.

pub mod aim;
pub mod motion;
pub mod rules;
pub mod state;
pub mod verdict;

/// What one check found in one tick.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Flag {
    /// The pitch is outside -90 to 90 degrees: vanilla clamps it, so the
    /// client was modified (the "bad packets" check of most anti-cheats).
    Pitch(f32),
    /// The player moved this many blocks in one tick, more than any legal
    /// movement allows (speed, fly, blink and teleport hacks).
    Speed(f64),
    /// The pitch changes share no step that a mouse can make: the rotation
    /// came from code (aimbots, kill aura, smooth aim assist). The value is
    /// the largest step that fits all the changes of the window.
    Aim(f32),
    /// The client says it flies, but the player may not fly: vanilla only
    /// starts flying when the host allows it (fly hacks).
    Fly,
    /// The player went this many blocks past what the vanilla client can do
    /// (see [`predict`](crate::movement::predict)).
    Predict(f64),
}

impl Flag {
    /// The name of the check, as alerts show it.
    #[must_use]
    pub const fn check(&self) -> &'static str {
        match self {
            Self::Pitch(_) => "pitch",
            Self::Speed(_) => "speed",
            Self::Aim(_) => "aim",
            Self::Fly => "fly",
            Self::Predict(_) => "movement",
        }
    }
}
