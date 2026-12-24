//! The end of a connection that the instance asks for.

use crate::model::Text;
use crate::protocol::generated::play::clientbound::Disconnect;
use crate::protocol::marker;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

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
