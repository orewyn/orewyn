//! The inventory screens of a client: the kernel says what they hold, and the edge sends it.

use orewyn_model::item::{FurnaceTimes, Window};
use orewyn_protocol::generated::play::clientbound::{
    ContainerClose, ContainerSetContent, ContainerSetData, OpenScreen, SetHeldSlot,
};
use orewyn_protocol::generated::types::ItemStack as Wire;
use orewyn_protocol::{PrefixedVec, VarInt, marker};

use crate::components::ComponentCodec;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::items::wire;
use crate::states::world::component;

/// The slots of the player's own inventory below every container.
pub(crate) const PLAYER_SLOTS: usize = 36;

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
    ) -> Result<(), EdgeError> {
        let items: Vec<Wire> = window
            .slots
            .iter()
            .map(|s| wire(codec, s.as_ref()))
            .collect();
        let cursor = wire(codec, window.cursor.as_ref());
        let Some(menu) = window.menu else {
            self.lower = items.iter().skip(9).take(PLAYER_SLOTS).cloned().collect();
            self.own.clone_from(&items);
            return self.contents(io, 0, items, cursor).await;
        };
        let lower = items.len().saturating_sub(PLAYER_SLOTS);
        self.lower = items.iter().skip(lower).cloned().collect();
        if self.open != Some(window.id) {
            io.send(&OpenScreen {
                container_id: VarInt(window.id),
                menu: VarInt(menu),
                title: component(&window.title)?,
            })
            .await?;
            self.open = Some(window.id);
            self.shown = None;
        }
        // A burning furnace changes its timers each tick and its items seldom.
        let same = self
            .shown
            .as_ref()
            .is_some_and(|w| w.slots == window.slots && w.cursor == window.cursor);
        if !same || window.furnace.is_none() {
            self.contents(io, window.id, items, cursor).await?;
        }
        if let Some(times) = window.furnace {
            data(io, window.id, times).await?;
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

async fn data(io: &mut Io<marker::Play>, id: i32, t: FurnaceTimes) -> Result<(), EdgeError> {
    let values = [t.lit, t.lit_total, t.cooked, t.cook_total];
    for (property, value) in (0..).zip(values) {
        io.send(&ContainerSetData {
            container_id: VarInt(id),
            id: property,
            value: i16::try_from(value).unwrap_or(i16::MAX),
        })
        .await?;
    }
    Ok(())
}

pub(crate) async fn held_slot(io: &mut Io<marker::Play>, slot: u8) -> Result<(), EdgeError> {
    io.send(&SetHeldSlot {
        slot: VarInt(slot.into()),
    })
    .await
}
