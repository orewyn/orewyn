//! `minecart-ticks` of the behaviour export.

use wasmtime::component::{ComponentType, Lift, Lower};

use super::BEHAVIOURS;
use crate::kernel::{CartMove, ClaimedCart, Lent, PluginFault};
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;

type Vector = (f64, f64, f64);

/// `minecart` of the behaviour.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a fact of the cart, which the plugin gets as it is"
)]
#[derive(Clone, ComponentType, Lower)]
#[component(record)]
struct WitCart {
    uuid: String,
    kind: String,
    position: Vector,
    velocity: Vector,
    yaw: f32,
    pitch: f32,
    #[component(name = "on-ground")]
    on_ground: bool,
    flipped: bool,
    weightless: bool,
    ridden: bool,
    fill: Option<u8>,
    push: Vector,
}

/// `minecart-move` of the behaviour.
#[derive(Clone, Copy, ComponentType, Lift)]
#[component(record)]
struct WitMove {
    position: Vector,
    velocity: Vector,
    yaw: f32,
    pitch: f32,
    #[component(name = "on-ground")]
    on_ground: bool,
    flipped: bool,
    push: Vector,
    collided: bool,
}

impl From<&ClaimedCart> for WitCart {
    fn from(c: &ClaimedCart) -> Self {
        Self {
            uuid: c.uuid.to_string(),
            kind: c.kind.to_owned(),
            position: c.position.into(),
            velocity: c.velocity.into(),
            yaw: c.yaw,
            pitch: c.pitch,
            on_ground: c.on_ground,
            flipped: c.flipped,
            weightless: c.weightless,
            ridden: c.ridden,
            fill: c.fill,
            push: c.push.into(),
        }
    }
}

impl From<WitMove> for CartMove {
    fn from(m: WitMove) -> Self {
        Self {
            position: m.position.into(),
            velocity: m.velocity.into(),
            yaw: m.yaw,
            pitch: m.pitch,
            on_ground: m.on_ground,
            flipped: m.flipped,
            push: m.push.into(),
            collided: m.collided,
        }
    }
}

type Carts<'a> = (WitWorld, u64, &'a [WitCart]);
type Moves = (Result<Vec<WitMove>, String>,);

impl Cell {
    /// Calls `minecart-ticks`; the move of each cart.
    pub(crate) fn minecart_ticks(
        &mut self,
        level: &Lent,
        seed: u64,
        carts: &[ClaimedCart],
    ) -> Result<Vec<CartMove>, PluginFault> {
        let carts: Vec<WitCart> = carts.iter().map(WitCart::from).collect();
        self.claim_call(|copy| {
            let params = |world| -> Carts<'_> { (world, seed, &carts) };
            copy.with_level::<_, Moves>(level, BEHAVIOURS, "minecart-ticks", params)
                .map(|(r,)| r.map(|moves| moves.into_iter().map(CartMove::from).collect()))
        })
    }
}
