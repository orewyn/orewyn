//! The gestures of a mob: what its client plays once, by an entity event of vanilla and not by
//! its metadata.

/// A gesture that the mind of a mob has its clients show, as vanilla's client of 26.4.1
/// does. Each is for the types that it names: another type shows nothing, and the instance
/// logs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobGesture {
    /// The swing of an attack: of an `iron_golem`, `hoglin`, `zoglin`, `ravager` or `warden`.
    Attack,
    /// An `iron_golem` holds out a poppy, until [`Self::TakeBackFlower`] or for 20 seconds.
    OfferFlower,
    /// An `iron_golem` puts the poppy away.
    TakeBackFlower,
    /// A `ravager` is stunned, for 2 seconds.
    Stun,
    /// A `ravager` roars. The clients near it also push their own players away.
    Roar,
    /// The tendrils of a `warden` shake.
    ShakeTendrils,
    /// A `warden` shows its sonic boom. It hurts nobody: that is the mind's to do.
    SonicBoom,
}

impl MobGesture {
    /// Every gesture, in the order of the bytes of an answer.
    pub(crate) const ALL: [Self; 7] = [
        Self::Attack,
        Self::OfferFlower,
        Self::TakeBackFlower,
        Self::Stun,
        Self::Roar,
        Self::ShakeTendrils,
        Self::SonicBoom,
    ];

    /// The entity event that shows it on a mob of the type `kind`, without `minecraft:`.
    /// `None` when the type has no such gesture.
    #[must_use]
    pub fn entity_event(self, kind: &str) -> Option<i8> {
        match (self, kind) {
            (Self::Attack, "iron_golem" | "hoglin" | "zoglin" | "ravager" | "warden") => Some(4),
            (Self::OfferFlower, "iron_golem") => Some(11),
            (Self::TakeBackFlower, "iron_golem") => Some(34),
            (Self::Stun, "ravager") => Some(39),
            (Self::Roar, "ravager") => Some(69),
            (Self::ShakeTendrils, "warden") => Some(61),
            (Self::SonicBoom, "warden") => Some(62),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MobGesture;

    #[test]
    fn each_type_has_its_own_gestures() {
        let events = |kind| MobGesture::ALL.map(|g| g.entity_event(kind));
        let none = None;
        assert_eq!(
            events("ravager"),
            [Some(4), none, none, Some(39), Some(69), none, none]
        );
        assert_eq!(
            events("warden"),
            [Some(4), none, none, none, none, Some(61), Some(62)]
        );
        for kind in ["hoglin", "zoglin"] {
            assert_eq!(events(kind), [Some(4), none, none, none, none, none, none]);
        }
        assert_eq!(events("cow"), [none; 7]);
    }
}
