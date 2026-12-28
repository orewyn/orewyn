//! What a client is told about itself by entity events and game events: its operator
//! level, which its shortcuts such as the game mode switcher need, its debug screen and
//! its recipe book.

use crate::protocol::generated::play::clientbound::{EntityEvent, GameEvent};
use crate::protocol::marker;

use super::Control;
use crate::edge::{error::EdgeError, io::Io};

/// The first of vanilla's five entity events that tell a client its operator
/// level.
const OPERATOR_LEVEL_EVENT: u8 = 24;
/// The entity event that hides debug information; the one below it shows it again.
const REDUCED_DEBUG_EVENT: i8 = 22;
/// The game event that says whether only unlocked recipes can be crafted.
const LIMITED_CRAFTING_EVENT: u8 = 12;

impl Control {
    /// Tells the client its own operator level, 0 to 4.
    pub(super) async fn tell_operator_level(
        &self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        let event_id = i8::try_from(OPERATOR_LEVEL_EVENT + self.operator_level.min(4))
            .map_err(|e| EdgeError::Setup(e.to_string()))?;
        let entity_id = self.entity_id;
        io.send(&EntityEvent {
            entity_id,
            event_id,
        })
        .await
    }

    pub(super) async fn set_operator_level(
        &mut self,
        io: &mut Io<marker::Play>,
        level: u8,
    ) -> Result<(), EdgeError> {
        self.operator_level = level;
        self.tell_operator_level(io).await
    }

    /// Tells the client whether its debug screen hides coordinates and the like.
    pub(super) async fn set_reduced_debug(
        &self,
        io: &mut Io<marker::Play>,
        reduced: bool,
    ) -> Result<(), EdgeError> {
        let event_id = REDUCED_DEBUG_EVENT + i8::from(!reduced);
        let entity_id = self.entity_id;
        io.send(&EntityEvent {
            entity_id,
            event_id,
        })
        .await
    }
}

/// Tells the client whether its recipe book can craft only what is unlocked.
pub(super) async fn limited_crafting(io: &mut Io<marker::Play>, on: bool) -> Result<(), EdgeError> {
    io.send(&GameEvent {
        event: LIMITED_CRAFTING_EVENT,
        param: f32::from(u8::from(on)),
    })
    .await
}
