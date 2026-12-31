//! The kinds of thrown things and what sets each apart.

use super::Flight;

/// What a thrown thing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thrown {
    Snowball,
    IceBall,
    Egg,
    EnderPearl,
    Arrow,
    Trident,
    WindCharge,
    Rocket,
    SplashPotion,
    LingeringPotion,
    ExperienceBottle,
    /// Only a dispenser shoots one.
    SmallFireball,
    /// Only a mob shoots one.
    LlamaSpit,
    /// The fireball of a ghast. Only a mob shoots one, and a player can turn it back.
    LargeFireball,
    /// Only a mob shoots one.
    WitherSkull,
    /// The dangerous skull of a wither. It is a `wither_skull` to clients.
    BlueWitherSkull,
    /// The fireball of the ender dragon. Only a mob shoots one.
    DragonFireball,
    /// Only a mob shoots one.
    BreezeWindCharge,
    /// Only a mob shoots one, at whom it goes for.
    ShulkerBullet,
}

impl Thrown {
    /// The thing that a player throws with an item.
    pub(super) fn of_item(item: &str) -> Option<Self> {
        match item {
            "minecraft:snowball" => Some(Self::Snowball),
            "minecraft:ice_ball" => Some(Self::IceBall),
            "minecraft:egg" | "minecraft:blue_egg" | "minecraft:brown_egg" => Some(Self::Egg),
            "minecraft:ender_pearl" => Some(Self::EnderPearl),
            "minecraft:wind_charge" => Some(Self::WindCharge),
            "minecraft:splash_potion" => Some(Self::SplashPotion),
            "minecraft:lingering_potion" => Some(Self::LingeringPotion),
            "minecraft:experience_bottle" => Some(Self::ExperienceBottle),
            _ => None,
        }
    }

    /// Its entity type, without `minecraft:`.
    pub(super) const fn entity(self) -> &'static str {
        match self {
            Self::Snowball => "snowball",
            Self::IceBall => "ice_ball",
            Self::Egg => "egg",
            Self::EnderPearl => "ender_pearl",
            Self::Arrow => "arrow",
            Self::Trident => "trident",
            Self::WindCharge => "wind_charge",
            Self::BreezeWindCharge => "breeze_wind_charge",
            Self::Rocket => "firework_rocket",
            Self::SplashPotion => "splash_potion",
            Self::LingeringPotion => "lingering_potion",
            Self::ExperienceBottle => "experience_bottle",
            Self::SmallFireball => "small_fireball",
            Self::LlamaSpit => "llama_spit",
            Self::LargeFireball => "fireball",
            Self::WitherSkull | Self::BlueWitherSkull => "wither_skull",
            Self::DragonFireball => "dragon_fireball",
            Self::ShulkerBullet => "shulker_bullet",
        }
    }

    /// How fast a player throws it, and the degrees that it goes above the look.
    pub(super) const fn thrown_at(self) -> (f64, f32) {
        match self {
            Self::SplashPotion | Self::LingeringPotion => (0.5, -20.0),
            Self::ExperienceBottle => (0.7, -20.0),
            _ => (1.5, 0.0),
        }
    }

    /// How one that starts at `position` flies. A rocket goes straight the way it is shot.
    pub(super) const fn flight(self, position: [f64; 3], velocity: [f64; 3]) -> Flight {
        match self {
            Self::Arrow => Flight::arrow(position, velocity),
            Self::Trident => Flight::trident(position, velocity),
            Self::WindCharge | Self::BreezeWindCharge => Flight::wind(position, velocity),
            Self::Rocket => Flight::rocket(position, velocity, true),
            Self::SplashPotion | Self::LingeringPotion => Flight::potion(position, velocity),
            Self::ExperienceBottle => Flight::bottle(position, velocity),
            Self::SmallFireball => Flight::fireball(position, velocity),
            Self::LlamaSpit => Flight::spit(position, velocity),
            Self::LargeFireball | Self::DragonFireball => {
                Flight::large_fireball(position, velocity)
            }
            Self::WitherSkull => Flight::wither_skull(position, velocity),
            Self::BlueWitherSkull => Flight::blue_wither_skull(position, velocity),
            Self::ShulkerBullet => Flight::bullet(position, velocity),
            Self::Snowball | Self::IceBall | Self::Egg | Self::EnderPearl => {
                Flight::thrown(position, velocity)
            }
        }
    }

    /// Ticks before the same player can throw one again: the item's `use_cooldown`.
    pub(super) const fn cooldown(self) -> u32 {
        match self {
            Self::EnderPearl => 20,
            Self::WindCharge => 10,
            Self::Snowball
            | Self::IceBall
            | Self::Egg
            | Self::Arrow
            | Self::Trident
            | Self::Rocket
            | Self::SplashPotion
            | Self::LingeringPotion
            | Self::ExperienceBottle
            | Self::SmallFireball
            | Self::LlamaSpit
            | Self::LargeFireball
            | Self::WitherSkull
            | Self::BlueWitherSkull
            | Self::DragonFireball
            | Self::BreezeWindCharge
            | Self::ShulkerBullet => 0,
        }
    }

    /// Ticks of flight before a hit can turn one: vanilla's `WindCharge.noDeflectTicks`.
    pub(super) const fn calm(self) -> u8 {
        match self {
            Self::WindCharge => 5,
            _ => 0,
        }
    }

    /// Whether it speeds up as it goes and explodes where it ends, as vanilla's
    /// `LargeFireball` and `WitherSkull`.
    pub(super) const fn explodes(self) -> bool {
        matches!(
            self,
            Self::LargeFireball | Self::WitherSkull | Self::BlueWitherSkull
        )
    }

    /// Whether it bursts in a gust of wind where it ends.
    pub(super) const fn gusts(self) -> bool {
        matches!(self, Self::WindCharge | Self::BreezeWindCharge)
    }

    /// Whether it flies by itself until it meets something or leaves the world.
    pub(super) const fn driven(self) -> bool {
        self.explodes()
            || self.gusts()
            || matches!(
                self,
                Self::SmallFireball | Self::DragonFireball | Self::ShulkerBullet
            )
    }

    pub(super) const fn throw_sound(self) -> &'static str {
        match self {
            Self::Snowball => "entity.snowball.throw",
            Self::IceBall => "entity.ice_ball.throw",
            Self::Egg => "entity.egg.throw",
            Self::EnderPearl => "entity.ender_pearl.throw",
            Self::Arrow => "entity.arrow.shoot",
            Self::Trident => "item.trident.throw",
            Self::WindCharge => "entity.wind_charge.throw",
            Self::BreezeWindCharge => "entity.breeze.shoot",
            Self::Rocket => "item.crossbow.shoot",
            Self::SplashPotion => "entity.splash_potion.throw",
            Self::LingeringPotion => "entity.lingering_potion.throw",
            Self::ExperienceBottle => "entity.experience_bottle.throw",
            Self::SmallFireball => "entity.blaze.shoot",
            Self::LlamaSpit => "entity.llama.spit",
            Self::LargeFireball => "entity.ghast.shoot",
            Self::WitherSkull | Self::BlueWitherSkull => "entity.wither.shoot",
            Self::DragonFireball => "entity.ender_dragon.shoot",
            Self::ShulkerBullet => "entity.shulker.shoot",
        }
    }
}
