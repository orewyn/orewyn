use crate::vanilla::progress::TagKind;

/// What one condition field of a trigger is checked against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An item predicate.
    Item,
    /// Item predicates that the whole inventory must satisfy (`items`).
    Inventory,
    /// Item predicates that must each match a different list entry.
    DistinctItems,
    /// A loot condition on an entity or a location.
    Condition,
    /// Conditions that must each match a different list entry.
    DistinctConditions,
    /// Conditions that must each match some list entry.
    Conditions,
    /// One identifier or several, or a tag.
    Ids(TagKind),
    /// Block state properties.
    State,
    /// A number or a `min`/`max` range.
    Range,
    /// A number that the fact must reach.
    Least,
    /// A distance predicate.
    Distance,
    /// A location predicate.
    Location,
    /// A predicate on a damage dealt or taken.
    Damage,
    /// A predicate on the source of a damage.
    DamageSource,
    /// Inventory slot counts.
    Slots,
    /// Status effects the player must have.
    Effects,
}

/// One condition field of a trigger.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// The key in the advancement's `conditions`.
    pub condition: &'static str,
    /// The fact path it is checked against.
    pub fact: &'static [&'static str],
    /// How it is checked.
    pub kind: Kind,
}

impl Field {
    /// A field checked against the fact of the same or another name.
    #[must_use]
    pub const fn new(condition: &'static str, fact: &'static [&'static str], kind: Kind) -> Self {
        Self {
            condition,
            fact,
            kind,
        }
    }
}

/// A trigger's conditions. Every trigger also takes `player`.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    /// The condition fields.
    pub fields: &'static [Field],
    /// The fact whose value picks the criteria worth checking; empty for none.
    pub subject: &'static [&'static str],
}
