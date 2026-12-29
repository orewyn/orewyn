//! What a player hits or uses, for `orewyn:player/attack` and `interact-entity`.

use orewyn_contracts::contracts::Handle;

/// An entity that is not a player.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetEntity {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// The plugin that spawned it, or empty.
    pub plugin: String,
    /// That plugin's number for it, or 0.
    pub number: u32,
    /// Its UUID; 0 for a minecart.
    pub uuid: u128,
    /// Where it is.
    pub position: [f64; 3],
    /// The width and height of its hit box; 0 for one that has none.
    pub size: [f64; 2],
}

/// A position and a size of an entity are finite.
impl Eq for TargetEntity {}

/// Who or what is hit or used.
#[derive(Debug, Clone, PartialEq)]
pub enum HitTarget {
    /// A player.
    Player(Handle),
    /// Any other entity.
    Entity(TargetEntity),
}

// A position and a size are finite, so equality is total.
impl Eq for HitTarget {}
