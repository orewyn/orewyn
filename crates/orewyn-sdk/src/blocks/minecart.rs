//! The minecarts that a plugin moves.

use crate::world::exports::orewyn::block::behaviour::{
    Minecart as WitCart, MinecartMove as WitMove,
};
use crate::{Uuid, Vec3};

/// A minecart that the plugin moves in place of the core (`#[orewyn::minecart_tick]`,
/// `minecarts = true` in the manifest). The handler changes where it is. The other fields say
/// what it is.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a fact of the cart, which the plugin gets as it is"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct Minecart {
    /// Its identity.
    pub uuid: Uuid,
    /// Its type, without `minecraft:`, such as `chest_minecart`.
    pub kind: alloc::string::String,
    /// Its feet.
    pub position: Vec3,
    /// In blocks per tick, with what pushes, hits and explosions added since its last move.
    /// Each part is cut to 10 either way.
    pub velocity: Vec3,
    /// In degrees.
    pub yaw: f32,
    /// In degrees.
    pub pitch: f32,
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Whether the yaw is turned around, as the cart rides backwards.
    pub flipped: bool,
    /// What drives a furnace cart that has fuel, and zero for every other cart. The core
    /// takes it back only for a cart with fuel.
    pub push: Vec3,
    /// Set it when something stopped the cart sideways, which sets off a TNT cart that moves
    /// fast.
    pub collided: bool,
    /// Whether gravity leaves it alone (`NoGravity`).
    pub weightless: bool,
    /// Whether someone sits in it.
    pub ridden: bool,
    /// How full the slots of a chest or hopper cart are, as the comparator signal (0 to 15).
    /// `None` for another cart and for one whose loot has yet to fill it.
    pub fill: Option<u8>,
}

fn vector((x, y, z): (f64, f64, f64)) -> Vec3 {
    Vec3::from([x, y, z])
}

fn tuple(v: Vec3) -> (f64, f64, f64) {
    let [x, y, z] = <[f64; 3]>::from(v);
    (x, y, z)
}

impl Minecart {
    pub(crate) fn from_wit(c: &WitCart) -> Self {
        let kind = c.kind.strip_prefix("minecraft:").unwrap_or(&c.kind);
        Self {
            uuid: c.uuid.parse().unwrap_or_default(),
            kind: kind.into(),
            position: vector(c.position),
            velocity: vector(c.velocity),
            yaw: c.yaw,
            pitch: c.pitch,
            on_ground: c.on_ground,
            flipped: c.flipped,
            push: vector(c.push),
            collided: false,
            weightless: c.weightless,
            ridden: c.ridden,
            fill: c.fill,
        }
    }

    pub(crate) fn to_wit(&self) -> WitMove {
        WitMove {
            position: tuple(self.position),
            velocity: tuple(self.velocity),
            yaw: self.yaw,
            pitch: self.pitch,
            on_ground: self.on_ground,
            flipped: self.flipped,
            push: tuple(self.push),
            collided: self.collided,
        }
    }
}
