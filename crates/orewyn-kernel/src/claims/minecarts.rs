//! The minecarts that a plugin moves
//! ([ADR-4072](../../../../docs/adr/ADR-4072-a-plugin-moves-the-minecarts.md)): what it gets of
//! each, and what it says of it.

use super::table::Claimed;

/// The most blocks per tick along an axis, as vanilla caps the motion that it loads.
const FASTEST: f64 = 10.0;
/// The farthest that a cart can be from the middle of its world, as vanilla caps positions.
const FARTHEST: f64 = 3.0e7;

/// A minecart that a plugin moves, as it is at the start of its move.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a fact of the cart, which the plugin gets as it is"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimedCart {
    /// The identity that clients and plugins know it by.
    pub uuid: uuid::Uuid,
    /// Its entity type.
    pub kind: &'static str,
    /// Its feet.
    pub position: [f64; 3],
    /// Blocks per tick.
    pub velocity: [f64; 3],
    /// Degrees.
    pub yaw: f32,
    /// Degrees.
    pub pitch: f32,
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Whether its yaw is turned around.
    pub flipped: bool,
    /// Whether gravity leaves it alone.
    pub weightless: bool,
    /// Whether someone sits in it.
    pub ridden: bool,
    /// The comparator signal of the slots of a chest or hopper cart.
    pub fill: Option<u8>,
    /// What drives a furnace cart.
    pub push: [f64; 3],
}

/// Where a minecart is after the move that its plugin made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartMove {
    /// Its feet.
    pub position: [f64; 3],
    /// Blocks per tick.
    pub velocity: [f64; 3],
    /// Degrees.
    pub yaw: f32,
    /// Degrees.
    pub pitch: f32,
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Whether its yaw is turned around.
    pub flipped: bool,
    /// What drives a furnace cart.
    pub push: [f64; 3],
    /// Whether something stopped it sideways.
    pub collided: bool,
}

impl CartMove {
    /// The move with its speeds cut to what a cart can have, or `None` if a cart cannot be
    /// where it says.
    fn sound(mut self) -> Option<Self> {
        let numbers = self.position.iter().chain(&self.velocity).chain(&self.push);
        let finite = numbers.copied().all(f64::is_finite);
        let turned = self.yaw.is_finite() && self.pitch.is_finite();
        let near = self.position.iter().all(|v| v.abs() <= FARTHEST);
        self.velocity = self.velocity.map(|v| v.clamp(-FASTEST, FASTEST));
        self.push = self.push.map(|v| v.clamp(-FASTEST, FASTEST));
        (finite && turned && near).then_some(self)
    }
}

/// The answer of a plugin to `carts` carts, checked.
pub(crate) fn sound(carts: usize, moves: Vec<CartMove>) -> Option<Vec<CartMove>> {
    let all: Option<Vec<CartMove>> = moves.into_iter().map(CartMove::sound).collect();
    all.filter(|m| m.len() == carts)
}

impl Claimed {
    /// The plugin that moves the minecarts, so that the core moves none.
    pub(crate) fn minecarts(&self) -> Option<u16> {
        self.minecarts
    }
}

#[cfg(test)]
mod tests {
    use super::{CartMove, sound};

    const STILL: CartMove = CartMove {
        position: [0.0; 3],
        velocity: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
        on_ground: false,
        flipped: false,
        push: [0.0; 3],
        collided: false,
    };

    #[test]
    fn a_move_must_be_one_that_a_cart_can_make() {
        let fast = CartMove {
            velocity: [99.0, -99.0, 0.0],
            ..STILL
        };
        let kept = sound(1, vec![fast]).expect("a sound move");
        assert_eq!(kept.first().map(|m| m.velocity), Some([10.0, -10.0, 0.0]));
        let nowhere = CartMove {
            position: [f64::NAN, 0.0, 0.0],
            ..STILL
        };
        let far = CartMove {
            position: [4.0e7, 0.0, 0.0],
            ..STILL
        };
        let turned = CartMove {
            yaw: f32::INFINITY,
            ..STILL
        };
        for bad in [nowhere, far, turned] {
            assert!(sound(1, vec![bad]).is_none(), "{bad:?}");
        }
        assert!(sound(2, vec![STILL]).is_none());
    }
}
