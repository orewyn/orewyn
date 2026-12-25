//! The client side of a menu: what it shows, and clicking and closing it.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{ContainerClick, ContainerClose, RenameItem};
use crate::protocol::generated::types::{ContainerInput, DataComponent, ItemStack};
use crate::protocol::{BoundedString, PrefixedVec, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::markup::markup;
use crate::tools::testclient::seen::Seen;

/// The slots of the player's own inventory below a menu's slots.
const PLAYER_SLOTS: usize = 36;

/// One item of a menu as the client holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownItem {
    /// The slot, 0 at the top left.
    pub slot: usize,
    /// The ID in the item registry.
    pub item: i32,
    /// How many.
    pub count: i32,
    /// The display name as markup, if the menu set one.
    pub name: Option<String>,
    /// The lore lines, as markup.
    pub lore: Vec<String>,
}

fn shown(slot: usize, stack: &ItemStack) -> Option<ShownItem> {
    let ItemStack::Stack {
        count,
        item,
        components,
    } = stack
    else {
        return None;
    };
    let mut out = ShownItem {
        slot,
        item: item.0,
        count: count.0,
        name: None,
        lore: Vec::new(),
    };
    for c in &components.changes.added {
        match c {
            DataComponent::ItemName { value } => out.name = Some(markup(value)),
            DataComponent::Lore { value } => out.lore = value.iter().map(markup).collect(),
            _ => {}
        }
    }
    Some(out)
}

/// What a menu packet shows. Keeps the ID of the open screen for the clicks.
pub(crate) fn seen(open: &mut i32, packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
        Clientbound::OpenScreen(s) => {
            *open = s.container_id.0;
            // `generic_9x1` to `generic_9x6` are the first six menus.
            if s.menu.0 < 6 {
                Seen::MenuOpened {
                    rows: s.menu.0 + 1,
                    title: markup(&s.title),
                }
            } else {
                Seen::MenuScreenOpened {
                    screen: s.menu.0,
                    title: markup(&s.title),
                }
            }
        }
        Clientbound::ContainerSetContent(c) => {
            let slots = c.items.len().saturating_sub(PLAYER_SLOTS);
            Seen::MenuItems(
                c.items
                    .iter()
                    .take(slots)
                    .enumerate()
                    .filter_map(|(i, s)| shown(i, s))
                    .collect(),
            )
        }
        Clientbound::ContainerClose(_) => Seen::MenuClosed,
        _ => return None,
    })
}

impl TestClient {
    /// Clicks a slot of the open menu with a mouse button (0 left, 1 right),
    /// as a vanilla client picking the item up does.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn click_menu(&mut self, slot: i16, button: i8) -> Result<(), ClientError> {
        self.send_packet(&ContainerClick {
            container: VarInt(self.menu),
            state_id: VarInt(0),
            slot,
            button,
            input: ContainerInput::Pickup,
            changed_slots: PrefixedVec::new(Vec::new())
                .map_err(|_| ClientError::Unexpected("changed slots".into()))?,
            carried: None,
        })
        .await
    }

    /// Types a text in the text field of the open anvil screen.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn type_in_menu(&mut self, text: &str) -> Result<(), ClientError> {
        let name =
            BoundedString::new(text).map_err(|_| ClientError::Unexpected("a long text".into()))?;
        self.send_packet(&RenameItem { name }).await
    }

    /// Closes the open menu, as the escape key does.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn close_menu(&mut self) -> Result<(), ClientError> {
        self.send_packet(&ContainerClose {
            container: VarInt(self.menu),
        })
        .await
    }
}
