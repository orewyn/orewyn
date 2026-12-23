//! The end of a connection that the instance asks for.

use orewyn_model::Text;
use orewyn_protocol::generated::play::clientbound::Disconnect;
use orewyn_protocol::marker;

use crate::error::EdgeError;
use crate::io::Io;
use crate::states::world::component;

/// Says why and ends the connection, which the caller sees as an error.
pub(crate) async fn kick(io: &mut Io<marker::Play>, reason: &Text) -> Result<(), EdgeError> {
    let _ = io
        .send(&Disconnect {
            reason: component(reason)?,
        })
        .await;
    io.shutdown().await;
    Err(EdgeError::Refused(format!("kicked: {}", reason.to_plain())))
}
