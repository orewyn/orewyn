//! The inventory screens of a client: the kernel says what they hold, and the edge sends it.

mod merchant;
pub(super) mod properties;
mod recipes;

use crate::model::Experience;
use crate::model::item::{Stonecutter, Window};
use crate::protocol::generated::play::clientbound::{
    ContainerClose, ContainerSetContent, MountScreenOpen, OpenScreen, SetExperience, SetHeldSlot,
};
use crate::protocol::generated::types::{ComponentPatch, ItemStack as Wire, ItemStackTemplate};
use crate::protocol::{Patch, PrefixedVec, VarInt, marker};

use crate::edge::components::ComponentCodec;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::items::wire;
use crate::edge::states::world::component;

/// The slots of the player's own inventory below every container.
pub(crate) const PLAYER_SLOTS: usize = 36;

/// The ID of a screen in the menu registry of the instance's data.
pub(super) fn menu_id(codec: &ComponentCodec, name: &str) -> Result<VarInt, EdgeError> {
    let id = codec.id("menu", name);
    id.map(VarInt)
        .ok_or_else(|| EdgeError::Setup(format!("no menu `{name}` in the data")))
}

/// What the client was told about its inventory.
#[derive(Debug, Default)]
pub(crate) struct Screens {
    /// The open container window; `None` for none.
    open: Option<i32>,
    /// The last contents of the open container window.
    shown: Option<Window>,
    /// The last contents of the player's own window.
    own: Vec<Wire>,
    /// The player's 36 slots, as a menu shows them.
    pub lower: Vec<Wire>,
    state: i32,
}

impl Screens {
    /// The open container window.
    pub(crate) fn open(&self) -> Option<i32> {
        self.open
    }

    /// The client's screen is gone without a packet.
    pub(crate) fn forget(&mut self) -> Option<i32> {
        self.shown = None;
        self.open.take()
    }

    async fn contents(
        &mut self,
        io: &mut Io<marker::Play>,
        id: i32,
        items: Vec<Wire>,
        cursor: Wire,
    ) -> Result<(), EdgeError> {
        self.state = self.state.wrapping_add(1) & 0x7fff;
        io.send(&ContainerSetContent {
            container_id: VarInt(id),
            state_id: VarInt(self.state),
            items: PrefixedVec::new(items)
                .map_err(|_| EdgeError::Setup("too many inventory slots".into()))?,
            carried_item: cursor,
        })
        .await
    }

    pub(crate) async fn show(
        &mut self,
        io: &mut Io<marker::Play>,
        codec: &ComponentCodec,
        window: Window,
        mount: Option<i32>,
    ) -> Result<(), EdgeError> {
        let items: Vec<Wire> = window
            .slots
            .iter()
            .map(|s| wire(codec, s.as_ref()))
            .collect();
        let cursor = wire(codec, window.cursor.as_ref());
        let preview = window.crafter.as_ref();
        let preview = preview.map(|c| wire(codec, c.result.as_ref()));
        let Some(menu) = window.menu.as_deref() else {
            self.lower = items.iter().skip(9).take(PLAYER_SLOTS).cloned().collect();
            self.own.clone_from(&items);
            return self.contents(io, 0, items, cursor).await;
        };
        let lower = items.len().saturating_sub(PLAYER_SLOTS);
        self.lower = items.iter().skip(lower).cloned().collect();
        let mut items = items;
        // The screen of a lectern shows its book alone.
        if menu == "lectern" {
            items.truncate(1);
        }
        if self.open != Some(window.id) {
            // The client filters this list by what it puts in a stonecutter.
            if let Some(cutter) = &window.stonecutter {
                recipes::send(io, &cutter.recipes, None).await?;
            }
            // And lets only what these sets name into a smithing table.
            if let Some(sets) = &window.smithing {
                recipes::send(io, &[], Some(sets)).await?;
            }
            if !open_screen(io, codec, &window, menu, mount).await? {
                return Ok(());
            }
            self.open = Some(window.id);
            self.shown = None;
        }
        // A burning furnace and a brewing stand change their timers each tick and its items seldom.
        let same = self
            .shown
            .as_ref()
            .is_some_and(|w| w.slots == window.slots && w.cursor == window.cursor);
        items.extend(preview);
        if !same || window.timers.is_none() {
            self.contents(io, window.id, items, cursor).await?;
        }
        if let Some(times) = window.timers {
            properties::send(io, window.id, properties::timers(times)).await?;
        }
        if let Some(Stonecutter { selected, .. }) = &window.stonecutter {
            let value = selected.and_then(|s| i16::try_from(s).ok());
            properties::send(io, window.id, [value.unwrap_or(-1)]).await?;
        }
        if let Some(page) = window.page.or(window.loom) {
            properties::send(io, window.id, [page]).await?;
        }
        if let Some(cost) = window.repair_cost {
            let cost = i16::try_from(cost).unwrap_or(i16::MAX);
            properties::send(io, window.id, [cost]).await?;
        }
        if let Some(screen) = &window.crafter {
            properties::send(io, window.id, properties::crafter(screen)).await?;
        }
        if let Some(beacon) = window.beacon {
            properties::send(io, window.id, properties::beacon(beacon)).await?;
        }
        if let Some(screen) = &window.merchant {
            // Only a villager restocks: a plugin's offers say nothing of it.
            let restocks = window.plugin_menu.is_none();
            merchant::send(io, codec, window.id, screen, restocks).await?;
        }
        if let Some(screen) = window.enchanting {
            properties::send(io, window.id, properties::enchanting(screen)).await?;
        }
        self.shown = Some(window);
        Ok(())
    }

    /// Sends the player's own window again, as after a respawn or a click on a menu.
    pub(crate) async fn resend_own(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        if self.own.is_empty() {
            return Ok(());
        }
        self.contents(io, 0, self.own.clone(), Wire::Empty).await
    }

    pub(crate) async fn close(
        &mut self,
        io: &mut Io<marker::Play>,
        id: i32,
    ) -> Result<(), EdgeError> {
        if self.open != Some(id) {
            return Ok(());
        }
        self.forget();
        io.send(&ContainerClose {
            container_id: VarInt(id),
        })
        .await
    }
}

/// A stack of `count` of an item without changed components.
pub(super) fn template(item: i32, count: u8) -> ItemStackTemplate {
    ItemStackTemplate {
        item: VarInt(item),
        count: VarInt(count.into()),
        components: ComponentPatch {
            changes: Patch {
                added: Vec::new(),
                removed: Vec::new(),
            },
        },
    }
}

pub(crate) async fn held_slot(io: &mut Io<marker::Play>, slot: u8) -> Result<(), EdgeError> {
    io.send(&SetHeldSlot {
        slot: VarInt(slot.into()),
    })
    .await
}

pub(crate) async fn experience(
    io: &mut Io<marker::Play>,
    experience: Experience,
) -> Result<(), EdgeError> {
    let int = |v| VarInt(i32::try_from(v).unwrap_or(i32::MAX));
    io.send(&SetExperience {
        progress: experience.progress,
        level: int(experience.level),
        total: int(experience.total),
    })
    .await
}

/// Opens the screen of `window` on the client: that of the mount with the client's ID
/// `mount`, else the menu `menu`. Returns whether it did.
async fn open_screen(
    io: &mut Io<marker::Play>,
    codec: &ComponentCodec,
    window: &Window,
    menu: &str,
    mount: Option<i32>,
) -> Result<bool, EdgeError> {
    let container_id = VarInt(window.id);
    if let Some(screen) = window.mount {
        // The client has seen every mount that it can use.
        let Some(entity_id) = mount else {
            return Ok(false);
        };
        io.send(&MountScreenOpen {
            container_id,
            inventory_columns: VarInt(screen.columns.into()),
            entity_id,
        })
        .await?;
    } else {
        io.send(&OpenScreen {
            container_id,
            menu: menu_id(codec, menu)?,
            title: component(&window.title)?,
        })
        .await?;
    }
    Ok(true)
}
