//! How a monster fights and celebrates.

use super::NpcForm;

impl NpcForm {
    /// A zombie, skeleton, piglin or illager that attacks: it raises its arms or weapon.
    /// A `skeleton` or `illusioner` with a bow in its hand draws it.
    #[must_use]
    pub fn aggressive(self) -> Self {
        self.flag("aggressive", true)
    }

    /// A `pillager` or `piglin` that loads its crossbow.
    #[must_use]
    pub fn charging_crossbow(self) -> Self {
        self.flag("charging_crossbow", true)
    }

    /// The spell that an `evoker` or `illusioner` casts: `none`, `summon_vex`, `fangs`,
    /// `wololo`, `disappear` or `blindness`.
    #[must_use]
    pub fn spell(self, name: &str) -> Self {
        self.named("spell", name)
    }

    /// An illager, `witch` or `ravager` that celebrates.
    #[must_use]
    pub fn celebrating(self) -> Self {
        self.flag("celebrating", true)
    }

    /// An `allay` or `piglin` that dances.
    #[must_use]
    pub fn dancing(self) -> Self {
        self.flag("dancing", true)
    }

    /// A `witch` that drinks.
    #[must_use]
    pub fn drinking(self) -> Self {
        self.flag("drinking", true)
    }

    /// A `vex` that charges.
    #[must_use]
    pub fn charging(self) -> Self {
        self.flag("charging", true)
    }
}
