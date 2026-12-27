//! An action of one player, on its way from the edge to the kernel.

use std::time::Instant;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::ClientAction;

/// An action of one player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Acted {
    /// Who.
    pub uuid: Uuid,
    /// What.
    pub action: ClientAction,
    /// When it arrived: microseconds after the kernel took the actions of the tick
    /// before. The kernel sets it from [`Acted::received`] and recordings keep it.
    #[serde(default)]
    pub arrival: u32,
    /// When the instance got it from the client. [`EdgeLink::acted`](crate::model::EdgeLink::acted)
    /// sets it; a recorded action has none, so a replay keeps its `arrival`.
    #[serde(skip)]
    pub received: Option<Instant>,
}

// NaN and infinity never get in (see `new`), so equality is total.
impl Eq for Acted {}

impl Acted {
    /// An action, or `None` when a value is not finite (such a position has no
    /// section) or a position is outside the range of the world
    /// ([ADR-0534](../../../../../docs/adr/ADR-0534-refuse-a-position-outside-the-world.md)).
    #[must_use]
    pub fn new(uuid: Uuid, action: ClientAction) -> Option<Self> {
        action.is_valid().then_some(Self {
            uuid,
            action,
            arrival: 0,
            received: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::model::{Movement, Ride, Steering, VehicleMove};

    fn coordinate() -> impl Strategy<Value = f64> {
        prop_oneof![any::<f64>(), -4e7..4e7, Just(3e7), Just(-2e7)]
    }

    proptest! {
        #[test]
        fn only_a_position_in_the_range_of_the_world_is_taken(
            position in [coordinate(), coordinate(), coordinate()],
        ) {
            let [x, y, z] = position;
            let inside = x.abs() <= 3e7 && y.abs() <= 2e7 && z.abs() <= 3e7;
            let walk = ClientAction::Move(Movement {
                position: Some(position),
                rotation: None,
                on_ground: false,
                horizontal_collision: false,
            });
            let drive = ClientAction::VehicleMove(Box::new(VehicleMove {
                to: Steering { position, yaw: 0.0, pitch: 0.0, on_ground: false },
                ride: Ride::default(),
            }));
            for action in [walk, drive] {
                prop_assert_eq!(Acted::new(Uuid::nil(), action).is_some(), inside);
            }
        }
    }
}
