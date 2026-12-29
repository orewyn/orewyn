//! What a mob that died gives its loot table.

use super::LootStack;

/// What dealt the last blow to a mob.
#[derive(Debug, Clone, Copy)]
pub enum Slayer<'a> {
    /// A player, with what they hold.
    Player(Option<&'a LootStack>),
    /// A mob of this type, such as `minecraft:skeleton`.
    Mob(&'a str),
}

/// A mob that died, for what it drops.
#[derive(Debug, Clone, Copy)]
pub struct EntityLoot<'a> {
    /// The world where it died.
    pub world: &'a str,
    /// The seed of that world, which seeds the table's random sequence.
    pub world_seed: i64,
    /// Its type, such as `minecraft:cow`.
    pub entity: &'a str,
    /// The colour of a sheep.
    pub color: Option<&'a str>,
    /// The variant of a type that has one, such as `warm` for a chicken.
    pub variant: Option<&'a str>,
    /// Whether a sheep is sheared.
    pub sheared: bool,
    /// The size of a slime or magma cube.
    pub size: Option<i32>,
    /// Whether it burns, which cooks its meat.
    pub on_fire: bool,
    /// What dealt the last blow. `None` for the surroundings, such as fire or a fall.
    pub killer: Option<Slayer<'a>>,
    /// The type of the entity that dealt the blow, such as `minecraft:arrow`, when it is not
    /// the killer itself.
    pub direct: Option<&'a str>,
    /// The damage type of the last blow, such as `minecraft:fall`.
    pub damage: Option<&'a str>,
    /// Whether a player hurt it shortly before it died, whatever dealt the last blow.
    pub by_player: bool,
    /// The table to roll instead of the one of `entity`. An empty name rolls none.
    pub table: Option<&'a str>,
}
