//! What a client did in play, in neutral types: the one path for every
//! client event ([ADR 0132](../../../docs/adr/0132-client-events.md)).
//!
//! A new client event is a variant here, an arm in [`ClientAction::event`],
//! an entry in `wit/loam/player/events.toml`, a case of the WIT variant and
//! an SDK type. The queue, the raising and the ordering are shared.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::menu::MenuId;

/// One movement packet. A packet that only turns has no position, one that
/// only moves has no rotation, and one that only reports flags has neither.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Movement {
    /// The new position `[x, y, z]`, finite.
    pub position: Option<[f64; 3]>,
    /// The new look direction `[yaw, pitch]`, finite.
    pub rotation: Option<[f32; 2]>,
    /// The client says it stands on the ground.
    pub on_ground: bool,
    /// The client says it pushes against a wall.
    pub horizontal_collision: bool,
}

/// A click on a slot of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct MenuClick {
    /// Which menu.
    pub menu: MenuId,
    /// The slot, 0 at the top left.
    pub slot: u8,
    /// The mouse button: 0 left, 1 right.
    pub button: u8,
    /// Whether the player held shift.
    pub shift: bool,
}

/// Something a client did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClientAction {
    /// `loam:player/move`.
    Move(Movement),
    /// `loam:player/pong`: the answer to a ping.
    Pong(i32),
    /// `loam:player/menu-click`: a click on a slot of an open menu.
    MenuClick(MenuClick),
    /// `loam:player/menu-closed`: the client's menu closed.
    MenuClosed(MenuId),
    /// The client confirmed its `n`th teleport that the kernel ordered.
    /// Not an event: the kernel uses it to take moves again after a setback.
    Confirmed(u32),
}

impl ClientAction {
    /// The event that plugins subscribe to, if this action raises one.
    #[must_use]
    pub const fn event(&self) -> Option<&'static str> {
        match self {
            Self::Move(_) => Some("loam:player/move"),
            Self::Pong(_) => Some("loam:player/pong"),
            Self::MenuClick(_) => Some("loam:player/menu-click"),
            Self::MenuClosed(_) => Some("loam:player/menu-closed"),
            Self::Confirmed(_) => None,
        }
    }

    fn is_finite(&self) -> bool {
        match self {
            Self::Move(m) => {
                m.position.is_none_or(|p| p.iter().all(|v| v.is_finite()))
                    && m.rotation.is_none_or(|r| r.iter().all(|v| v.is_finite()))
            }
            Self::Pong(_) | Self::MenuClick(_) | Self::MenuClosed(_) | Self::Confirmed(_) => true,
        }
    }
}

/// An action of one player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Acted {
    /// Who.
    pub uuid: Uuid,
    /// What.
    pub action: ClientAction,
}

// NaN and infinity never get in (see `new`), so equality is total.
impl Eq for Movement {}
impl Eq for ClientAction {}
impl Eq for Acted {}

impl Acted {
    /// An action, or `None` when a value is not finite: such a position has
    /// no section.
    #[must_use]
    pub fn new(uuid: Uuid, action: ClientAction) -> Option<Self> {
        action.is_finite().then_some(Self { uuid, action })
    }
}
