//! The numbers of the game, and the arithmetic on them. Nothing here calls the host.

/// A player's health.
pub const HEALTH: u32 = 20;
/// How far a swing reaches.
pub const REACH: f64 = 3.5;
/// Ticks between two swings that count.
pub const SWING_COOLDOWN: u64 = 10;
/// The wool that one purchase gives.
pub const WOOL_BUNDLE: u32 = 16;
const MAX_LEVEL: u32 = 3;

/// What a player carries: the plugin keeps it, because a client holds no items here.
#[derive(Debug, Clone, Copy, Default)]
pub struct Purse {
    pub iron: u32,
    pub crystals: u32,
    pub wool: u32,
    pub blade: u32,
    pub armour: u32,
}

/// What the shop sells.
#[derive(Debug, Clone, Copy)]
pub enum Ware {
    Wool,
    Blade,
    Armour,
}

impl Ware {
    pub const ALL: [(u8, Self); 3] = [(11, Self::Wool), (13, Self::Blade), (15, Self::Armour)];

    /// The item and name the menu shows, and the price as `(iron, crystals)`.
    pub const fn listing(self) -> (&'static str, &'static str, (u32, u32)) {
        match self {
            Self::Wool => ("white_wool", "16 wool", (4, 0)),
            Self::Blade => ("iron_sword", "Sharper blade", (12, 0)),
            Self::Armour => ("iron_chestplate", "Armour", (0, 4)),
        }
    }
}

impl Purse {
    /// Pays for `ware` and hands it over. `false` when it costs too much or is at its limit.
    pub fn buy(&mut self, ware: Ware) -> bool {
        let (_, _, (iron, crystals)) = ware.listing();
        let full = match ware {
            Ware::Wool => false,
            Ware::Blade => self.blade >= MAX_LEVEL,
            Ware::Armour => self.armour >= MAX_LEVEL,
        };
        if full || self.iron < iron || self.crystals < crystals {
            return false;
        }
        self.iron -= iron;
        self.crystals -= crystals;
        match ware {
            Ware::Wool => self.wool += WOOL_BUNDLE,
            Ware::Blade => self.blade += 1,
            Ware::Armour => self.armour += 1,
        }
        true
    }
}

/// The health that a hit takes from a wearer of `defender`'s armour.
pub const fn damage(attacker: Purse, defender: Purse) -> u32 {
    4 + 2 * attacker.blade - defender.armour
}

/// The distance along the look `[yaw, pitch]` from `eye` to the box of a player standing at
/// `feet`, if the look meets it.
pub fn aim(eye: [f64; 3], [yaw, pitch]: [f32; 2], feet: [f64; 3]) -> Option<f64> {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let look = [
        -libm::sin(yaw) * libm::cos(pitch),
        -libm::sin(pitch),
        libm::cos(yaw) * libm::cos(pitch),
    ];
    // The player's box, a little generous.
    let low = [feet[0] - 0.4, feet[1], feet[2] - 0.4];
    let high = [feet[0] + 0.4, feet[1] + 1.9, feet[2] + 0.4];
    let (mut near, mut far) = (0.0_f64, f64::INFINITY);
    for axis in 0..3 {
        let a = (low[axis] - eye[axis]) / look[axis];
        let b = (high[axis] - eye[axis]) / look[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shop_takes_the_price_once_and_stops_at_the_limit() {
        let mut purse = Purse {
            iron: 40,
            ..Purse::default()
        };
        assert!(purse.buy(Ware::Wool));
        assert_eq!((purse.iron, purse.wool), (36, WOOL_BUNDLE));
        assert!((0..MAX_LEVEL).all(|_| purse.buy(Ware::Blade)));
        assert!(!purse.buy(Ware::Blade));
        assert!(!purse.buy(Ware::Armour), "no crystals");
        assert_eq!(purse.iron, 0);
    }

    #[test]
    fn a_look_meets_only_what_is_in_front() {
        let eye = [0.0, 1.62, 0.0];
        // Yaw 0 looks towards +z.
        assert!(aim(eye, [0.0, 0.0], [0.0, 0.0, 2.0]).is_some_and(|d| d < REACH));
        assert_eq!(aim(eye, [0.0, 0.0], [0.0, 0.0, -2.0]), None);
        assert_eq!(aim(eye, [0.0, 0.0], [2.0, 0.0, 2.0]), None);
    }
}
