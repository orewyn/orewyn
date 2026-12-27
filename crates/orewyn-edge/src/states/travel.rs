//! The cookies and the transfer that move a player to another instance.

use crate::model::Travel;
use crate::protocol::generated::play::clientbound::{StoreCookie, Transfer};
use crate::protocol::{BoundedString, PrefixedBytes, PrefixedVec, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::identifier;

pub(super) async fn send(io: &mut Io<marker::Play>, travel: Travel) -> Result<(), EdgeError> {
    match travel {
        Travel::StoreCookie { key, data } => {
            let payload = PrefixedBytes::new(data).map_err(|e| EdgeError::Setup(e.to_string()))?;
            let key = identifier(&key)?;
            io.send(&StoreCookie { key, payload }).await
        }
        Travel::Transfer { host, port } => {
            io.send(&Transfer {
                host: BoundedString::truncated(&host),
                port: VarInt(port.into()),
                properties: PrefixedVec::empty(),
            })
            .await
        }
        // Play takes this one itself: it ends the state.
        Travel::Switch { .. } => Ok(()),
    }
}
