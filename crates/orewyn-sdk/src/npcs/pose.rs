//! The poses of an NPC.

/// A pose that an NPC keeps. Not every kind shows every pose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NpcPose {
    /// Upright.
    Standing,
    /// Gliding with an elytra.
    FallFlying,
    /// Lying asleep.
    Sleeping,
    /// Swimming.
    Swimming,
    /// Spinning, as with a Riptide trident.
    SpinAttack,
    /// Sneaking.
    Crouching,
    /// A goat or frog about to jump.
    LongJumping,
    /// Falling over dead.
    Dying,
    /// A croaking frog.
    Croaking,
    /// A frog catching with its tongue.
    UsingTongue,
    /// Sitting, as a camel does. See also [`NpcForm::sitting`](super::NpcForm::sitting).
    Sitting,
    /// A roaring warden or ravager.
    Roaring,
    /// A sniffing warden or sniffer.
    Sniffing,
    /// A warden coming out of the ground.
    Emerging,
    /// Digging into the ground.
    Digging,
    /// A breeze sliding.
    Sliding,
    /// A breeze shooting.
    Shooting,
    /// A breeze inhaling.
    Inhaling,
}

impl NpcPose {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Standing => "standing",
            Self::FallFlying => "fall_flying",
            Self::Sleeping => "sleeping",
            Self::Swimming => "swimming",
            Self::SpinAttack => "spin_attack",
            Self::Crouching => "crouching",
            Self::LongJumping => "long_jumping",
            Self::Dying => "dying",
            Self::Croaking => "croaking",
            Self::UsingTongue => "using_tongue",
            Self::Sitting => "sitting",
            Self::Roaring => "roaring",
            Self::Sniffing => "sniffing",
            Self::Emerging => "emerging",
            Self::Digging => "digging",
            Self::Sliding => "sliding",
            Self::Shooting => "shooting",
            Self::Inhaling => "inhaling",
        }
    }
}
