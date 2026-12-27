//! The client side of written books and the sign editor: what they show, and typing on a sign.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::SignUpdate;
use crate::protocol::generated::types::{DataComponent, ItemStack};
use crate::protocol::{BoundedString, Position, TextComponent, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::markup::markup;
use crate::tools::testclient::message_click;
use crate::tools::testclient::seen::Seen;

/// The last written book that the client was given and the sign editor that it was last shown.
#[derive(Debug, Default)]
pub(crate) struct Written {
    pages: Vec<TextComponent>,
    /// The sign and the face of the editor.
    sign: Option<(Position, VarInt)>,
}

/// The pages of the written book that a packet puts in a slot.
fn pages(stack: &ItemStack) -> Option<Vec<TextComponent>> {
    let ItemStack::Stack { components, .. } = stack else {
        return None;
    };
    components.changes.added.iter().find_map(|c| match c {
        DataComponent::WrittenBookContent { value } => {
            Some(value.pages.iter().map(|p| p.raw.clone()).collect())
        }
        _ => None,
    })
}

impl Written {
    fn keep<'a>(&mut self, stacks: impl IntoIterator<Item = &'a ItemStack>) {
        // ponytail: one book, so a test that holds two sees the later slot's pages; keep
        // them by slot when a test needs both.
        if let Some(pages) = stacks.into_iter().filter_map(pages).last() {
            self.pages = pages;
        }
    }
}

impl TestClient {
    /// Keeps what a packet says about a book or a sign editor; a book that opens is seen.
    pub(crate) fn written(&mut self, packet: &Clientbound) -> Option<Seen> {
        match packet {
            Clientbound::SetPlayerInventory(s) => {
                self.written.keep([&s.item]);
                None
            }
            Clientbound::ContainerSetSlot(s) => {
                self.written.keep([&s.item]);
                None
            }
            Clientbound::ContainerSetContent(c) => {
                self.written.keep(c.items.iter());
                None
            }
            Clientbound::OpenBook(_) => {
                let pages = &self.written.pages;
                for page in pages {
                    message_click::keep_of(&mut self.message_click, page);
                }
                Some(Seen::WrittenBook(pages.iter().map(markup).collect()))
            }
            Clientbound::OpenSignEditor(o) => {
                self.written.sign = Some((o.pos, o.slot));
                None
            }
            _ => None,
        }
    }

    /// Sends four lines as the sign editor that was last opened does, also when that editor
    /// is closed again; without one, the lines go to a sign that nothing opened.
    ///
    /// # Errors
    ///
    /// Fails on a line that the protocol cannot carry, or a closed connection.
    pub async fn type_sign(&mut self, lines: &[String; 4]) -> Result<(), ClientError> {
        let long = |_| ClientError::Unexpected("a long line".into());
        let at = Position::new(0, 0, 0).map_err(|_| ClientError::Unexpected("no sign".into()))?;
        let (pos, slot) = self.written.sign.unwrap_or((at, VarInt(1)));
        let [a, b, c, d] = lines
            .each_ref()
            .map(|l| BoundedString::<384>::new(l.as_str()));
        let lines = [
            a.map_err(long)?,
            b.map_err(long)?,
            c.map_err(long)?,
            d.map_err(long)?,
        ];
        self.send_packet(&SignUpdate { pos, lines, slot }).await
    }
}
