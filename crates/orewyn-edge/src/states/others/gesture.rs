//! What the entities in view hold, wear and do
//! ([ADR-0256](../../../../../docs/adr/ADR-0256-equipment-swings-and-cracks.md)).

use crate::model::Tracked;
use crate::protocol::marker;

use super::Others;
use crate::edge::states::gestures;
use crate::edge::states::status_effects::send_attributes;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

impl Others {
    /// What an entity that the client shows holds, wears or does; nothing for another.
    pub(super) async fn gesture(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        change: Tracked,
        own: i32,
    ) -> Result<(), EdgeError> {
        match change {
            Tracked::Equipment { id, slots } => {
                if let Some(id) = self.shown_id(id).filter(|_| !self.is_lifeless(id)) {
                    gestures::equip(io, ctx, id, &slots).await?;
                }
            }
            Tracked::Swing {
                id,
                hand,
                animation,
            } => {
                let shown = |id| self.shown_id(id).filter(|_| !self.is_lifeless(id));
                if let Some(id) = id.map_or(Some(own), shown) {
                    gestures::swing(io, id, hand, animation).await?;
                }
            }
            Tracked::Attributes(id, states) => {
                if let Some(id) = self.shown_id(id).filter(|_| !self.is_lifeless(id)) {
                    send_attributes(io, ctx, id, &states).await?;
                }
            }
            Tracked::Turn { id, yaw, pitch } => {
                if let Some(id) = self.shown_id(id) {
                    gestures::turn(io, id, yaw, pitch).await?;
                }
            }
            Tracked::Status { id, event } => {
                if let Some(id) = self.shown_id(id) {
                    gestures::status(io, id, event).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
