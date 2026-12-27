//! Whether gravity pulls what is not an entity of the store: falling blocks, primed TNT, boats
//! and minecarts.

use crate::kernel::entities::naming::FLOATS;
use crate::model::Metadata;
use orewyn_model::wire::{Nbt, NbtCompound};

/// Vanilla's `NoGravity`, which the kernel reads and never changes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) enum Gravity {
    #[default]
    Pulls,
    Off,
}

impl Gravity {
    /// What the stored NBT of one of them says.
    pub(crate) fn stored(mut nbt: &[u8]) -> Self {
        let off = NbtCompound::decode_stored(&mut nbt)
            .is_ok_and(|c| matches!(c.get("NoGravity"), Some(Nbt::Byte(v)) if *v != 0));
        if off { Self::Off } else { Self::Pulls }
    }

    /// The fall that `pull` blocks per tick add to each tick.
    pub(crate) fn of(self, pull: f64) -> f64 {
        match self {
            Self::Pulls => pull,
            Self::Off => 0.0,
        }
    }

    /// What the clients, which fall it too, are told of it.
    pub(crate) fn told(self) -> Option<Metadata> {
        matches!(self, Self::Off).then_some(FLOATS)
    }
}
