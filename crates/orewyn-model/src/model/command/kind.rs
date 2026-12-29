//! What an argument of a command accepts.

/// What an argument accepts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ArgKind {
    /// One word.
    Word,
    /// The rest of the line.
    Text,
    /// A whole number in a range.
    Int {
        /// The least value.
        min: i32,
        /// The greatest value.
        max: i32,
    },
    /// `true` or `false`.
    Bool,
    /// One player: a name or a selector.
    Player,
    /// Players: a name or a selector.
    Players,
    /// One entity: a player's name, a UUID or a selector.
    Entity,
    /// Entities: a player's name, a UUID or a selector.
    Entities,
    /// Yaw and pitch, each a number or `~` with an offset.
    Rotation,
    /// Three coordinates, each a number or `~` with an offset.
    Position,
    /// One of these words.
    Choice(Vec<String>),
    /// The position of a block: three coordinates, whole numbers or `~` with an offset.
    BlockPos,
    /// A block state, such as `oak_stairs[facing=east]`.
    Block,
    /// A block or a block tag, with the properties that must match.
    BlockPredicate,
    /// A structure or a structure tag.
    Structure,
    /// A biome or a biome tag.
    Biome,
    /// A point of interest type or a tag of them.
    Poi,
    /// A number with a fraction in a range.
    Decimal {
        /// The least value.
        min: f64,
        /// The greatest value.
        max: f64,
    },
    /// A time such as `90`, `4.5s` or `2d`, read as ticks.
    Duration,
    /// The ID of an item, such as `minecraft:stone`.
    Item,
    /// The ID of a world.
    World,
    /// One player by name, who may be offline.
    OfflinePlayer,
    // Kinds are added at the end: the link between instances numbers them.
    /// A yaw, a number or `~` with an offset.
    Angle,
    /// Two coordinates, `x z`, each a number or `~` with an offset.
    Vec2,
    /// The column of a block, `x z`, whole numbers or `~` with an offset.
    ColumnPos,
    /// Axes, such as `xz`.
    Swizzle,
    /// A whole number or a range of them, such as `1..5`, `..5` or `3..`.
    IntRange,
    /// A number or a range of them.
    FloatRange,
    /// A namespaced ID, such as `minecraft:stone`.
    Id,
    /// An entry of a registry of [`REGISTRIES`], which the client completes.
    Resource(String),
    /// An entry of a registry or a `#` tag of it.
    ResourceOrTag(String),
    /// A UUID.
    Uuid,
    /// A word, or any text in quotes.
    Quoted,
    /// A text component in SNBT.
    Component,
    /// An NBT compound in SNBT.
    Nbt,
    /// Any NBT value in SNBT.
    NbtTag,
    /// A path into NBT.
    NbtPath,
    /// An item or a `#` tag with the components that must match.
    ItemPredicate,
    /// One slot of an inventory, such as `container.0`.
    Slot,
    /// Slots of an inventory, such as `container.*`.
    Slots,
    /// A particle with its options.
    Particle,
    /// The rest of the line, whose selectors are replaced by the names that they mean.
    Message,
    /// One score holder: a name that need not be a player, a UUID or a selector.
    ScoreHolder,
    /// Score holders: a name that need not be a player, a UUID, `*` or a selector.
    ScoreHolders,
}

// The bounds of a decimal are finite, never `NaN`.
impl Eq for ArgKind {}

impl ArgKind {
    /// Whether it takes the rest of the line.
    #[must_use]
    pub const fn greedy(&self) -> bool {
        matches!(self, Self::Text | Self::Message)
    }
}

/// The registries that [`ArgKind::Resource`] and [`ArgKind::ResourceOrTag`] may name: a
/// client that is told of one it does not have would leave.
pub const REGISTRIES: [&str; 16] = [
    "attribute",
    "banner_pattern",
    "block",
    "damage_type",
    "enchantment",
    "entity_type",
    "game_rule",
    "item",
    "mob_effect",
    "particle_type",
    "point_of_interest_type",
    "potion",
    "sound_event",
    "worldgen/biome",
    "worldgen/configured_feature",
    "worldgen/structure",
];
