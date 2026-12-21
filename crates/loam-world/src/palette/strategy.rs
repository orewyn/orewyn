//! How a paletted container picks its storage, with vanilla's thresholds.

/// What a container stores: block states or biomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    /// 4096 block states in a 16 by 16 by 16 chunk section.
    Blocks {
        /// Bits of a global ID: the ceiling of the log2 of the state count.
        global_bits: u8,
    },
    /// 4096 biomes, one for each block of a chunk section (vanilla 26.4.1's `createForBiomes`;
    /// the 64 noise biomes of generation are not stored).
    Biomes {
        /// Bits of a global ID: the ceiling of the log2 of the biome count.
        global_bits: u8,
    },
}

/// The kind of palette a container uses now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteKind {
    /// One value for every entry, no storage.
    Single,
    /// A short palette that is searched in order.
    Linear,
    /// A bigger palette with a lookup.
    Hash,
    /// No palette: the storage holds global IDs.
    Global,
}

/// The configuration for a number of bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Config {
    Single,
    Indirect { kind: PaletteKind, bits: u8 },
    Direct { bits: u8 },
}

impl Strategy {
    /// The number of entries in a container.
    #[must_use]
    pub fn size(self) -> usize {
        match self {
            Self::Blocks { .. } | Self::Biomes { .. } => 4096,
        }
    }

    /// Bits of a global ID.
    #[must_use]
    pub fn global_bits(self) -> u8 {
        match self {
            Self::Blocks { global_bits } | Self::Biomes { global_bits } => global_bits,
        }
    }

    /// Vanilla's `Strategy.getConfiguration`: blocks use a linear palette up to 4 bits (never
    /// fewer than 4), a hash palette up to 8 bits and global IDs above; biomes use a linear
    /// palette up to 4 bits (the bits as they are), a hash palette up to 8 bits and global IDs
    /// above.
    pub(crate) fn config(self, bits: u8) -> Config {
        match (self, bits) {
            (_, 0) => Config::Single,
            (Self::Blocks { .. }, 1..=4) => Config::Indirect {
                kind: PaletteKind::Linear,
                bits: 4,
            },
            (Self::Biomes { .. }, 1..=4) => Config::Indirect {
                kind: PaletteKind::Linear,
                bits,
            },
            (_, 5..=8) => Config::Indirect {
                kind: PaletteKind::Hash,
                bits,
            },
            _ => Config::Direct {
                bits: self.global_bits().max(1),
            },
        }
    }
}

/// The ceiling of the log2 of `n`, as `Mth.ceillog2`: 0 for 0 and 1.
#[must_use]
pub fn ceil_log2(n: u32) -> u8 {
    if n <= 1 {
        0
    } else {
        u8::try_from(32 - (n - 1).leading_zeros()).unwrap_or(32)
    }
}
