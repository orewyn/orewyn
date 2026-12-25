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
    /// An action, or `None` when a value is not finite: such a position has
    /// no section.
    #[must_use]
    pub fn new(uuid: Uuid, action: ClientAction) -> Option<Self> {
        action.is_finite().then_some(Self {
            uuid,
            action,
            arrival: 0,
            received: None,
        })
    }
}
