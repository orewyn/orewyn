//! The menu that a client has open (`host:menus`,
//! [ADR-0099](../../../../docs/adr/ADR-0099-plugin-menus.md)). The client
//! predicts what a click does to its items, so after every click the edge
//! sends the contents again: a click never moves an item.

use crate::model::{Acted, ClientAction, MENU_TEXT, Menu, MenuClick, MenuId, MenuScreen, MenuText};
use crate::protocol::generated::play::clientbound::{
    ContainerClose, ContainerSetContent, OpenScreen,
};
use crate::protocol::generated::play::serverbound::ContainerClick;
use crate::protocol::generated::types::{ContainerInput, ItemStack};
use crate::protocol::{PrefixedVec, Uuid, VarInt, marker};

use crate::edge::components::ComponentCodec;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::chat::illegal_char;
use crate::edge::states::items::wire;
use crate::edge::states::window::{PLAYER_SLOTS, menu_id, properties};
use crate::edge::states::world::component;

/// Container IDs that vanilla uses for chest screens.
const LAST_CONTAINER: i32 = 100;

/// The menu that the client has open, if any.
#[derive(Debug, Default)]
pub(crate) struct MenuView {
    /// The container ID of the last screen opened.
    container: i32,
    /// Counts the contents sent, for the client's `state_id`.
    state: i32,
    open: Option<Menu>,
}

impl MenuView {
    /// Opens the menu, or changes the contents when the client already has
    /// this screen open. Returns the other menu that this one replaced.
    pub(crate) async fn open(
        &mut self,
        io: &mut Io<marker::Play>,
        codec: &ComponentCodec,
        menu: Menu,
        lower: &[ItemStack],
    ) -> Result<Option<MenuId>, EdgeError> {
        let same = self.open.as_ref().is_some_and(|o| {
            (&o.id, o.rows, o.screen, &o.title) == (&menu.id, menu.rows, menu.screen, &menu.title)
        });
        if !same {
            self.container = self.container % LAST_CONTAINER + 1;
            io.send(&OpenScreen {
                container_id: VarInt(self.container),
                menu: menu_id(codec, &menu.screen_name())?,
                title: component(&menu.title)?,
            })
            .await?;
        }
        let replaced = self
            .open
            .replace(menu)
            .map(|o| o.id)
            .filter(|old| self.open.as_ref().is_some_and(|o| o.id != *old));
        self.send_contents(io, codec, lower).await?;
        Ok(replaced)
    }

    /// Closes the menu if it is this one.
    pub(crate) async fn close(
        &mut self,
        io: &mut Io<marker::Play>,
        id: &MenuId,
    ) -> Result<(), EdgeError> {
        if self.open.as_ref().is_none_or(|o| o.id != *id) {
            return Ok(());
        }
        self.open = None;
        io.send(&ContainerClose {
            container_id: VarInt(self.container),
        })
        .await
    }

    /// Closes whatever menu is open.
    pub(crate) async fn shut(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        self.open = None;
        io.send(&ContainerClose {
            container_id: VarInt(self.container),
        })
        .await
    }

    /// The client's screen is gone without a packet, as after a respawn.
    pub(crate) fn forget(&mut self) -> Option<MenuId> {
        self.open.take().map(|o| o.id)
    }

    /// A window of the kernel takes the screen. Returns the menu that it took it from,
    /// unless the window shows that same menu.
    pub(crate) fn taken_over(&mut self, by: Option<&MenuId>) -> Option<MenuId> {
        self.forget().filter(|old| Some(old) != by)
    }

    /// Whether a click or a close of this container ID is meant for the menu.
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub(crate) fn is_for(&self, container: i32) -> bool {
        self.open.is_some() && container == self.container
    }

    /// The client closed the screen with this container ID.
    pub(crate) fn closed(&mut self, container: i32) -> Option<MenuId> {
        (container == self.container).then(|| self.forget())?
    }

    /// The client clicked: the contents go again, which puts back what the
    /// client moved. A click on a slot of the menu is returned; the player's
    /// own slots, drags and drops are not reported.
    pub(crate) async fn clicked(
        &mut self,
        io: &mut Io<marker::Play>,
        codec: &ComponentCodec,
        click: &ContainerClick,
        lower: &[ItemStack],
    ) -> Result<Option<MenuClick>, EdgeError> {
        let seen = self.open.as_ref().and_then(|menu| {
            let shift = match click.input {
                ContainerInput::Pickup => false,
                ContainerInput::QuickMove => true,
                _ => return None,
            };
            let slot = u8::try_from(click.slot).ok()?;
            (click.container.0 == self.container && slot < menu.slots()).then(|| MenuClick {
                menu: menu.id.clone(),
                slot,
                button: u8::try_from(click.button).unwrap_or(0),
                shift,
            })
        });
        self.send_contents(io, codec, lower).await?;
        Ok(seen)
    }

    /// Sends the contents again, with an empty cursor.
    pub(crate) async fn send_contents(
        &mut self,
        io: &mut Io<marker::Play>,
        codec: &ComponentCodec,
        lower: &[ItemStack],
    ) -> Result<(), EdgeError> {
        let Some(menu) = &self.open else {
            return Ok(());
        };
        let slots = usize::from(menu.slots());
        let mut items = vec![ItemStack::Empty; slots + PLAYER_SLOTS];
        // The player's own slots show under the menu; no click moves them.
        for (slot, item) in items.iter_mut().skip(slots).zip(lower) {
            slot.clone_from(item);
        }
        let menu_is_anvil = is_anvil(menu);
        for item in &menu.items {
            if let Some(slot) = items.get_mut(usize::from(item.slot)) {
                *slot = wire(codec, Some(&item.stack));
            }
        }
        self.state = self.state.wrapping_add(1) & 0x7fff;
        io.send(&ContainerSetContent {
            container_id: VarInt(self.container),
            state_id: VarInt(self.state),
            items: PrefixedVec::new(items)
                .map_err(|_| EdgeError::Setup("too many menu slots".into()))?,
            carried_item: ItemStack::Empty,
        })
        .await?;
        // The client works out a level cost of its own as the player types; a menu has none.
        if menu_is_anvil {
            properties::send(io, self.container, [0]).await?;
        }
        Ok(())
    }

    /// The player typed in the text field: only an anvil screen has one. The contents go
    /// again, which takes away the result that the client made up.
    pub(crate) async fn typed(
        &mut self,
        io: &mut Io<marker::Play>,
        codec: &ComponentCodec,
        text: &str,
        lower: &[ItemStack],
    ) -> Result<Option<MenuText>, EdgeError> {
        let Some(menu) = self.open.as_ref().filter(|m| is_anvil(m)) else {
            return Ok(None);
        };
        let typed = anvil_name(text).map(|text| MenuText {
            menu: menu.id.clone(),
            text,
        });
        self.send_contents(io, codec, lower).await?;
        Ok(typed)
    }
}

/// The typed text as vanilla's anvil filters it; `None` where it refuses it.
pub(super) fn anvil_name(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !illegal_char(*c)).collect();
    (text.chars().count() <= MENU_TEXT).then_some(text)
}

fn is_anvil(menu: &Menu) -> bool {
    menu.screen == Some(MenuScreen::Anvil)
}

/// Tells the kernel that a menu closed without the client's doing.
pub(super) fn closed(ctx: &EdgeContext, player: Uuid, menu: MenuId) {
    if let Some(a) = Acted::new(player, ClientAction::MenuClosed(menu)) {
        ctx.link.acted(a);
    }
}
