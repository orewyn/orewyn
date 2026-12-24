//! The menu that a client has open (`host:menus`,
//! [ADR 0128](../../../../docs/adr/0128-plugin-menus.md)). The client
//! predicts what a click does to its items, so after every click the edge
//! sends the contents again: a click never moves an item.

use crate::model::{Acted, ClientAction, Menu, MenuClick, MenuId, MenuItem};
use crate::protocol::generated::play::clientbound::{
    ContainerClose, ContainerSetContent, OpenScreen,
};
use crate::protocol::generated::play::serverbound::ContainerClick;
use crate::protocol::generated::types::{ComponentPatch, ContainerInput, DataComponent, ItemStack};
use crate::protocol::{Patch, PrefixedVec, Uuid, VarInt, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::window::PLAYER_SLOTS;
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
        menu: Menu,
        lower: &[ItemStack],
    ) -> Result<Option<MenuId>, EdgeError> {
        let same = self
            .open
            .as_ref()
            .is_some_and(|o| o.id == menu.id && o.rows == menu.rows && o.title == menu.title);
        if !same {
            self.container = self.container % LAST_CONTAINER + 1;
            io.send(&OpenScreen {
                container_id: VarInt(self.container),
                // `generic_9x1` to `generic_9x6` are the first six menus.
                menu: VarInt(i32::from(menu.rows) - 1),
                title: component(&menu.title)?,
            })
            .await?;
        }
        let replaced = self
            .open
            .replace(menu)
            .map(|o| o.id)
            .filter(|old| self.open.as_ref().is_some_and(|o| o.id != *old));
        self.send_contents(io, lower).await?;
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

    /// The client's screen is gone without a packet, as after a respawn.
    pub(crate) fn forget(&mut self) -> Option<MenuId> {
        self.open.take().map(|o| o.id)
    }

    /// Whether a click or a close of this container ID is meant for the menu.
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
            (click.container.0 == self.container && slot < menu.rows * 9).then(|| MenuClick {
                menu: menu.id.clone(),
                slot,
                button: u8::try_from(click.button).unwrap_or(0),
                shift,
            })
        });
        self.send_contents(io, lower).await?;
        Ok(seen)
    }

    /// Sends the contents again, with an empty cursor.
    pub(crate) async fn send_contents(
        &mut self,
        io: &mut Io<marker::Play>,
        lower: &[ItemStack],
    ) -> Result<(), EdgeError> {
        let Some(menu) = &self.open else {
            return Ok(());
        };
        let slots = usize::from(menu.rows) * 9;
        let mut items = vec![ItemStack::Empty; slots + PLAYER_SLOTS];
        // The player's own slots show under the menu; no click moves them.
        for (slot, item) in items.iter_mut().skip(slots).zip(lower) {
            slot.clone_from(item);
        }
        for item in &menu.items {
            if let Some(slot) = items.get_mut(usize::from(item.slot)) {
                *slot = stack(item)?;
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
        .await
    }
}

fn stack(item: &MenuItem) -> Result<ItemStack, EdgeError> {
    let mut added = Vec::new();
    if let Some(name) = &item.name {
        added.push(DataComponent::ItemName {
            value: component(name)?,
        });
    }
    if !item.lore.is_empty() {
        let lines = item
            .lore
            .iter()
            .map(component)
            .collect::<Result<Vec<_>, _>>()?;
        added.push(DataComponent::Lore {
            value: PrefixedVec::new(lines)
                .map_err(|_| EdgeError::Setup("too many lore lines".into()))?,
        });
    }
    Ok(ItemStack::Stack {
        count: VarInt(item.count.into()),
        item: VarInt(item.item),
        components: ComponentPatch {
            changes: Patch {
                added,
                removed: Vec::new(),
            },
        },
    })
}

/// Tells the kernel that a menu closed without the client's doing.
pub(super) fn closed(ctx: &EdgeContext, player: Uuid, menu: MenuId) {
    if let Some(a) = Acted::new(player, ClientAction::MenuClosed(menu)) {
        ctx.link.acted(a);
    }
}
