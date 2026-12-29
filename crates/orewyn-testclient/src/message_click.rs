//! The client side of a click in a message: keeping it, and clicking.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::{Identifier, LengthPrefixed, Nbt, OptionalNbt, TextComponent};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

/// The click of the first span of a component that has a custom click.
fn find(node: &Nbt) -> Option<CustomClickAction> {
    match node {
        Nbt::List(list) => list.items().iter().find_map(find),
        Nbt::Compound(c) => {
            let own = c.get("click_event").and_then(Nbt::as_compound);
            let own = own.filter(|e| e.get("action").and_then(Nbt::as_str) == Some("custom"));
            own.and_then(|e| {
                Some(CustomClickAction {
                    id: Identifier::new(e.get("id")?.as_str()?).ok()?,
                    payload: LengthPrefixed(OptionalNbt(e.get("payload").cloned())),
                })
            })
            .or_else(|| c.get("with").and_then(find))
            .or_else(|| c.get("extra").and_then(find))
        }
        _ => None,
    }
}

/// Keeps the click of a message, to send it later.
pub(crate) fn keep(last: &mut Option<CustomClickAction>, packet: &Clientbound) {
    match packet {
        Clientbound::SystemChat(m) => keep_of(last, &m.content),
        Clientbound::DisguisedChat(m) => keep_of(last, &m.message),
        Clientbound::PlayerChat(m) => {
            keep_of(last, &m.chat_type.name);
            if let Some(target) = &m.chat_type.target_name {
                keep_of(last, target);
            }
        }
        _ => {}
    }
}

/// Keeps the click of a text that the client shows.
pub(crate) fn keep_of(last: &mut Option<CustomClickAction>, text: &TextComponent) {
    if let Some(click) = find(text.as_nbt()) {
        *last = Some(click);
    }
}

impl TestClient {
    /// The packet that a vanilla client sends for a click on the plugin click of
    /// the last message that had one.
    ///
    /// # Errors
    ///
    /// Fails when no message had one.
    pub fn message_click(&self) -> Result<CustomClickAction, ClientError> {
        let missing = || ClientError::Unexpected("no message with a click".into());
        self.message_click.clone().ok_or_else(missing)
    }
}
