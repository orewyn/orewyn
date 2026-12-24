//! The values of a crafter screen.

use crate::model::item::CrafterScreen;
use crate::protocol::generated::play::clientbound::ContainerSetData;
use crate::protocol::{VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The data slots of a crafter: nine for the disabled slots, then the signal.
pub(super) async fn send(
    io: &mut Io<marker::Play>,
    id: i32,
    crafter: &CrafterScreen,
) -> Result<(), EdgeError> {
    let disabled = (0..9).map(|slot| i16::from(crafter.disabled & 1 << slot != 0));
    let values = disabled.chain([i16::from(crafter.powered)]);
    for (property, value) in (0..).zip(values) {
        io.send(&ContainerSetData {
            container_id: VarInt(id),
            id: property,
            value,
        })
        .await?;
    }
    Ok(())
}
