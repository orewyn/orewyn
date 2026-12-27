//! Telling a client its own operator level, which its shortcuts such as the
//! game mode switcher need.

use crate::protocol::generated::play::clientbound::{EntityEvent, GameEvent};
use crate::protocol::marker;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The first of vanilla's five entity events that tell a client its operator
/// level.
const OPERATOR_LEVEL_EVENT: u8 = 24;

/// Tells the client its own operator level, 0 to 4.
pub(crate) async fn tell(
    io: &mut Io<marker::Play>,
    entity_id: i32,
    level: u8,
) -> Result<(), EdgeError> {
    let event_id = i8::try_from(OPERATOR_LEVEL_EVENT + level.min(4))
        .map_err(|e| EdgeError::Setup(e.to_string()))?;
    io.send(&EntityEvent {
        entity_id,
        event_id,
    })
    .await
}

/// The entity event that hides debug information; the one below it shows it again.
const REDUCED_DEBUG_EVENT: i8 = 22;

/// Tells the client whether its debug screen hides coordinates and the like.
pub(crate) async fn reduced_debug(
    io: &mut Io<marker::Play>,
    entity_id: i32,
    reduced: bool,
) -> Result<(), EdgeError> {
    let event_id = REDUCED_DEBUG_EVENT + i8::from(!reduced);
    io.send(&EntityEvent {
        entity_id,
        event_id,
    })
    .await
}

/// The game event that says whether only unlocked recipes can be crafted.
const LIMITED_CRAFTING_EVENT: u8 = 12;

/// Tells the client whether its recipe book can craft only what is unlocked.
pub(crate) async fn limited_crafting(io: &mut Io<marker::Play>, on: bool) -> Result<(), EdgeError> {
    io.send(&GameEvent {
        event: LIMITED_CRAFTING_EVENT,
        param: f32::from(u8::from(on)),
    })
    .await
}
