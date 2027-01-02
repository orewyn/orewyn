//! What the kernel tells clients about a fight.

/// How an entity was hurt, as a client shows it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hurt {
    /// The damage type, such as `minecraft:player_attack`.
    pub kind: String,
    /// Who did it, by its stable kernel ID.
    pub attacker: Option<u64>,
    /// A critical hit, of the magic kind when true.
    pub critical: Option<bool>,
}

/// A death message as vanilla builds it: the client translates it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeathMessage {
    /// The translation key, such as `death.attack.player`.
    pub key: String,
    /// The names that fill it: the victim, then whoever else it names.
    pub args: Vec<String>,
    /// A translation key shown in square brackets as the last argument.
    pub link: Option<String>,
}

/// What a fight does to a client's own entity.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CombatCommand {
    /// Where it last died, which the client hears with its next join or respawn.
    LastDeath(Option<crate::model::BlockPlace>),
    /// What changed about its status effects.
    Effects(crate::model::EffectCommand),
    /// Its health and hunger, on each change.
    Health {
        /// Hit points.
        health: f32,
        /// Food points, 0 to 20.
        food: u32,
        /// Saturation.
        saturation: f32,
    },
    /// Its food or drink is used up: the client ends the use.
    Consumed,
    /// This entity event of the player itself, such as the one of a charge that hit.
    Status(i8),
    /// Before the totem animation that a plugin shows: the client takes the item of the
    /// animation from its main hand, which shows it until the animation is told.
    TotemOf {
        /// The selected hotbar slot.
        slot: u8,
        /// The item ID that the animation shows.
        item: String,
        /// What is in the slot.
        held: Option<Box<crate::model::item::ItemStack>>,
    },
    /// The tilt of a hurt that a plugin shows: the direction in degrees, relative to
    /// where the player looks.
    Tilt(f32),
    /// The air it has left, in ticks: the bubbles.
    Air(i32),
    /// The ticks of cold it took up: the frost.
    Frozen(i32),
    /// Its velocity: knockback.
    Velocity([f64; 3]),
    /// An explosion that it sees and hears.
    Explosion {
        /// Where.
        center: [f64; 3],
        /// Its strength.
        radius: f32,
        /// How many blocks it took.
        blocks: u32,
        /// The ID of its sound in the sound registry.
        sound: u32,
    },
    /// An explosion pushed it: added to the velocity that it has.
    Impulse([f64; 3]),
    /// It was hurt: the red flash, sound and tilt.
    Hurt {
        /// Who and how.
        hurt: Hurt,
        /// The direction of the tilt in degrees, relative to where it looks.
        yaw: f32,
    },
    /// It died: the death screen, or with `immediate` a respawn without one.
    Died {
        /// Why, unless the world's `show_death_messages` rule is off.
        message: Option<DeathMessage>,
        /// The world's `immediate_respawn` rule.
        immediate: bool,
    },
    /// Another player or the client's own died, to show as a system message.
    Announce(DeathMessage),
}
