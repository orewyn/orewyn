//! `minecart-ticks` of the behaviour export.

use wasmtime::component::{ComponentType, Lift, Lower};

use super::BEHAVIOURS;
use crate::kernel::{CartState, ClaimedCart, Lent, PluginFault};
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;

type Vector = (f64, f64, f64);

/// `minecart-state` of the behaviour.
#[derive(Clone, Copy, ComponentType, Lift, Lower)]
#[component(record)]
struct WitState {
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

/// `minecart` of the behaviour.
#[derive(Clone, ComponentType, Lower)]
#[component(record)]
struct WitCart {
    uuid: String,
    kind: String,
    state: WitState,
    weightless: bool,
    ridden: bool,
    fill: Option<u8>,
}

impl From<&ClaimedCart> for WitCart {
    fn from(c: &ClaimedCart) -> Self {
        let s = c.state;
        Self {
            uuid: c.uuid.to_string(),
            kind: c.kind.to_owned(),
            state: WitState {
                position: s.position.into(),
                velocity: s.velocity.into(),
                yaw: s.yaw,
                pitch: s.pitch,
                on_ground: s.on_ground,
                flipped: s.flipped,
                push: s.push.into(),
                collided: s.collided,
            },
            weightless: c.weightless,
            ridden: c.ridden,
            fill: c.fill,
        }
    }
}

impl From<WitState> for CartState {
    fn from(s: WitState) -> Self {
        Self {
            position: s.position.into(),
            velocity: s.velocity.into(),
            yaw: s.yaw,
            pitch: s.pitch,
            on_ground: s.on_ground,
            flipped: s.flipped,
            push: s.push.into(),
            collided: s.collided,
        }
    }
}

type Carts<'a> = (WitWorld, u64, &'a [WitCart]);
type Moves = (Result<Vec<WitState>, String>,);

impl Cell {
    /// Calls `minecart-ticks`; the move of each cart.
    pub(crate) fn minecart_ticks(
        &mut self,
        level: &Lent,
        seed: u64,
        carts: &[ClaimedCart],
    ) -> Result<Vec<CartState>, PluginFault> {
        let carts: Vec<WitCart> = carts.iter().map(WitCart::from).collect();
        self.claim_call(|copy| {
            let params = |world| -> Carts<'_> { (world, seed, &carts) };
            copy.with_level::<_, Moves>(level, BEHAVIOURS, "minecart-ticks", params)
                .map(|(r,)| r.map(|moves| moves.into_iter().map(CartState::from).collect()))
        })
    }
}
