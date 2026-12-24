//! Vanilla's `PathType` and the malus of each.

/// Declares the path types in vanilla's order (the order breaks ties).
macro_rules! path_types {
    ($($name:ident = $malus:literal,)*) => {
        /// What a block, or the space a mob would fill, is for pathfinding.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        #[allow(missing_docs, reason = "the names are vanilla's")]
        pub enum PathType { $($name,)* }

        impl PathType {
            /// Every type, in vanilla's order.
            pub const ALL: [Self; 27] = [$(Self::$name,)*];
            /// The default cost of each type; negative means impassable.
            const DEFAULT_MALUS: [f32; 27] = [$($malus,)*];
        }
    };
}

path_types! {
    Blocked = -1.0,
    Open = 0.0,
    Walkable = 0.0,
    WalkableDoor = 0.0,
    DropDown = 0.0,
    PowderSnow = -1.0,
    OnTopOfPowderSnow = 0.0,
    Fence = -1.0,
    Lava = -1.0,
    Water = 8.0,
    WaterBorder = 8.0,
    Rail = 0.0,
    UnpassableRail = -1.0,
    FireInNeighbor = 8.0,
    Fire = 16.0,
    DamagingInNeighbor = 8.0,
    Damaging = -1.0,
    DoorOpen = 0.0,
    DoorWoodClosed = -1.0,
    DoorIronClosed = -1.0,
    Breach = 4.0,
    Leaves = -1.0,
    Sticky = 8.0,
    AvoidInAir = 0.0,
    DamageCautious = 0.0,
    OnTopOfDropDown = 0.0,
    BigMobsCloseToDanger = 4.0,
}

impl PathType {
    /// The bit of this type in a set of types.
    pub(super) const fn bit(self) -> u32 {
        // Fieldless enum: the cast is the declaration index.
        1 << (self as u32)
    }

    /// The type that vanilla calls `name`, such as `DAMAGE_CAUTIOUS`, in any case
    /// and with or without underscores.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let plain = name.replace('_', "");
        Self::ALL
            .into_iter()
            .find(|kind| format!("{kind:?}").eq_ignore_ascii_case(&plain))
    }

    /// The default cost; negative means impassable.
    #[must_use]
    pub const fn default_malus(self) -> f32 {
        Self::DEFAULT_MALUS[self as usize]
    }
}

/// The cost of each path type for one mob (`Mob.pathfindingMalus`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Malus([f32; 27]);

impl Default for Malus {
    fn default() -> Self {
        Self(PathType::DEFAULT_MALUS)
    }
}

impl Malus {
    /// The cost of `kind`.
    #[must_use]
    pub const fn get(&self, kind: PathType) -> f32 {
        self.0[kind as usize]
    }

    /// Overrides the cost of `kind`; negative makes it impassable.
    pub const fn set(&mut self, kind: PathType, cost: f32) {
        self.0[kind as usize] = cost;
    }

    /// The bits of the costs, for a cache key.
    pub(super) fn bits(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.iter().map(|c| u64::from(c.to_bits()))
    }
}
