//! What a provider of mobs sets on how one of its mobs looks
//! ([ADR-0726](https://github.com/orewyn/orewyn/blob/main/docs/adr/ADR-0726-the-provider-of-mobs-sets-how-they-look.md)).

use crate::world::tag::{Compound, Tag};

/// The values of a mob's looks that change, by their keys, such as `variant`, `pose` or
/// `collar_color`. A key that is not set keeps what the mob shows, so set only what changes.
/// The instance refuses a key that the type does not have, and a value that the key does not
/// take. The keys are those of the looks of an NPC, but for `baby` and `size`, which are
/// the body's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MobLooks(Compound);

impl MobLooks {
    /// Sets a key that takes a name of vanilla, without `minecraft:`: `variant`, `color`,
    /// `markings`, `collar_color`, `pose`, `state`, `phase`, `weather_state`, `attach_face`,
    /// `profession` or `villager_type`. An evoker or illusioner also has `spell`.
    ///
    /// The `state` of an armadillo is `idle`, `rolling`, `scared` or `unrolling`. That of a
    /// copper golem is `idle`, `getting_item`, `getting_no_item`, `dropping_item` or
    /// `dropping_no_item`. The `phase` of an ender dragon is `holding_pattern`, `strafe_player`,
    /// `landing_approach`, `landing`, `takeoff`, `sitting_flaming`, `sitting_scanning`,
    /// `sitting_attacking`, `charging_player`, `dying` or `hovering`. That of a sniffer is `idling`, `feeling_happy`, `scenting`,
    /// `sniffing`, `searching`, `digging` or `rising`.
    #[must_use]
    pub fn name(mut self, key: &str, name: &str) -> Self {
        self.0.insert(key.into(), Tag::String(name.into()));
        self
    }

    /// Sets a key that is on or off: `sitting`, `sleeping`, `tamed`, `sheared`, `charged`,
    /// `pumpkin`, `standing`, `resting`, `dancing` or `playing_dead`.
    ///
    /// A fox also has `crouching`, `interested`, `pouncing` and `faceplanted`. A panda also has
    /// `eating`, `rolling`, `sneezing` and `on_back`. A strider has `cold`.
    ///
    /// A bee has `angry` and `stung`, which has lost its sting. A cat has `lying` and `relaxed`,
    /// and a creaking `active` and `crumbling`.
    ///
    /// Monsters have `aggressive`, `celebrating`, `charging_crossbow`, `drinking` and `charging`.
    /// A guardian has `moving`.
    ///
    /// An enderman has `angry`, which opens its mouth.
    #[must_use]
    pub fn flag(mut self, key: &str, on: bool) -> Self {
        self.0.insert(key.into(), Tag::Byte(on.into()));
        self
    }

    /// Sets a key that takes a number: the `level` of a villager, the `puff_state` of a
    /// pufferfish or the `peek` of a shulker. A warden has `anger`, from 0 to 150.
    ///
    /// The `carried_block` of an enderman is a block state ID, and 0 is none.
    #[must_use]
    pub fn number(mut self, key: &str, value: i32) -> Self {
        self.0.insert(key.into(), Tag::Int(value));
        self
    }

    /// Whether nothing is set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The values by their keys.
    #[must_use]
    pub fn values(&self) -> &Compound {
        &self.0
    }

    pub(super) fn from_values(values: Compound) -> Self {
        Self(values)
    }
}
