//! What players do, as the kernel tells their advancements.

/// A stack as advancements look at it: the item's name and the count.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedItem {
    /// `minecraft:stick`.
    pub name: String,
    /// How many.
    pub count: u8,
}

/// A block as advancements look at it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedBlock {
    /// `minecraft:oak_door`.
    pub name: String,
    /// The properties of its state.
    pub state: Vec<(String, String)>,
}

/// A place: a position, its biome's ID and its dimension type.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Whereabouts {
    /// Where.
    pub position: [f64; 3],
    /// The ID in the biome registry, when the chunk is loaded.
    pub biome: Option<u32>,
    /// `minecraft:the_nether`.
    pub dimension: String,
}

/// The player who did something.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Doer {
    /// Where the player is.
    pub at: Whereabouts,
    /// The stacks in the main hand, off hand, head, chest, legs and feet.
    pub equipment: [Option<DeedItem>; 6],
}

/// How a block was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BlockDeed {
    /// The player placed it.
    Placed,
    /// The player used an item on it.
    ItemUsedOn,
    /// The player used it, with an item or without.
    Used,
    /// The player used it, not using the item.
    UsedWithoutItem,
}

/// Something that a player did or that happened to them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Deed {
    /// One tick of holding the use of an item.
    UsingItem {
        /// The item in use.
        item: DeedItem,
        /// The type of the entity that the player sees through a spyglass.
        looking_at: Option<String>,
    },
    /// One second online: vanilla's `tick` and `location`.
    Second,
    /// A stack of the inventory changed.
    Inventory {
        /// The stack that is new in its slot.
        changed: DeedItem,
        /// Every stack.
        items: Vec<DeedItem>,
        /// The occupied, full and empty slots.
        slots: [u32; 3],
    },
    /// A block was placed or used.
    Block {
        /// How.
        how: BlockDeed,
        /// The block.
        block: DeedBlock,
        /// The centre of the block.
        at: Whereabouts,
        /// The stack in the main hand.
        tool: Option<DeedItem>,
        /// Whether the smoke of a lit campfire reaches the block.
        smokey: bool,
    },
    /// The player moved into a block.
    Entered(DeedBlock),
    /// The player changed dimension.
    ChangedDimension {
        /// The dimension type it left.
        from: String,
        /// The one it is in now.
        to: String,
    },
    /// The player came back to the overworld from the nether.
    NetherTravel {
        /// Where in the overworld it left.
        start: Whereabouts,
    },
    /// The player hit another player, or another player hit them.
    Hit {
        /// Whether the player struck the blow.
        struck: bool,
        /// The damage before armour and effects.
        dealt: f32,
        /// What it cost in health and absorption.
        taken: f32,
    },
    /// The player killed an entity of this type, with its namespace.
    Killed(String),
    /// Another player killed the player.
    KilledByPlayer,
    /// An entity of this type, with its namespace, was built near the player.
    Summoned(String),
    /// The fall that started at `start` ended: the player landed or was caught.
    Fell {
        /// Where the fall started.
        start: Whereabouts,
    },
    /// The player began to fall after a wind burst threw it up.
    FellAfterExplosion {
        /// Where the player stood when the burst threw it.
        impact: Whereabouts,
        /// The type of what set off the burst.
        cause: String,
    },
    /// The player slid down the side of a block.
    SlidDown(DeedBlock),
    /// A fishing rod brought something in.
    Fished {
        /// The rod.
        rod: DeedItem,
        /// What was caught: the loot of a bite, or the item that the bobber hung on.
        item: Option<DeedItem>,
    },
    /// A bucket was filled.
    FilledBucket(DeedItem),
    /// A tool wore.
    Durability {
        /// The tool.
        item: DeedItem,
        /// The durability left.
        left: u32,
        /// The change, negative for wear.
        delta: i32,
    },
    /// A beacon near the player began to shine, with a pyramid of this many layers.
    ConstructBeacon(u8),
    /// The player used an eye of ender.
    UsedEnderEye {
        /// The column that it flies towards, `x` and `z`.
        target: [i32; 2],
    },
    /// A container filled itself from a loot table as the player opened it.
    ContainerLoot(String),
    /// The player crafted the recipe.
    Crafted(String),
    /// The player unlocked the recipe.
    Unlocked(String),
    /// A trade with a villager.
    Traded {
        /// The type of what the player traded with, with its namespace.
        villager: String,
        /// What it gave.
        item: DeedItem,
    },
    /// The player lay down in a bed.
    SleptInBed,
    /// Two animals that the player fed had a baby: their type, with its namespace.
    BredAnimals(String),
    /// They tamed an animal of this type.
    TamedAnimal(String),
    /// The player enchanted an item at an enchanting table.
    Enchanted {
        /// The item with its enchantments.
        item: DeedItem,
        /// The levels that it cost.
        levels: u8,
    },
    /// The player took the potion with this name from a brewing stand.
    BrewedPotion(String),
    /// The player got, kept longer or lost a status effect: those it has now, each with
    /// its name, amplifier and ticks left.
    EffectsChanged(Vec<(String, u8, i32)>),
    /// The player shot the crossbow.
    ShotCrossbow(DeedItem),
    /// A totem of undying saved the player.
    UsedTotem(DeedItem),
    /// A bolt near the player went out.
    LightningStrike {
        /// Where it came down.
        bolt: [f64; 3],
        /// The fires that it lit.
        blocks_set_on_fire: u32,
        /// The types of the entities near it that it did not hit.
        bystanders: Vec<String>,
    },
    /// The player's channeling trident called a bolt, which hit something.
    ChanneledLightning {
        /// The types of what it hit.
        victims: Vec<String>,
    },
}
