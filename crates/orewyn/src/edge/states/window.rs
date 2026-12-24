//! The inventory screens of a client: the kernel says what they hold, and the edge sends it.

use crate::model::Experience;
use crate::model::item::{CrafterScreen, Cut, FurnaceTimes, Stonecutter, Window};
use crate::protocol::generated::play::clientbound::{
    ContainerClose, ContainerSetContent, ContainerSetData, OpenScreen, SetExperience, SetHeldSlot,
    UpdateRecipes,
};
use crate::protocol::generated::types::{
    ComponentPatch, ItemStack as Wire, ItemStackTemplate, SlotDisplay, StonecutterRecipe,
};
use crate::protocol::{IdSet, Patch, PrefixedVec, VarInt, marker};

use crate::edge::components::ComponentCodec;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::items::wire;
use crate::edge::states::world::component;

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
        let preview = window.crafter.as_ref();
        let preview = preview.map(|c| wire(codec, c.result.as_ref()));
        let Some(menu) = window.menu else {
            self.lower = items.iter().skip(9).take(PLAYER_SLOTS).cloned().collect();
            self.own.clone_from(&items);
            return self.contents(io, 0, items, cursor).await;
        };
        let lower = items.len().saturating_sub(PLAYER_SLOTS);
        self.lower = items.iter().skip(lower).cloned().collect();
        if self.open != Some(window.id) {
            // The client filters this list by what it puts in a stonecutter.
            if let Some(cutter) = &window.stonecutter {
                recipes(io, &cutter.recipes).await?;
            }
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
        let mut items = items;
        items.extend(preview);
        if !same || window.furnace.is_none() {
            self.contents(io, window.id, items, cursor).await?;
        }
        if let Some(times) = window.furnace {
            data(io, window.id, times).await?;
        }
        if let Some(Stonecutter { selected, .. }) = &window.stonecutter {
            let value = selected.and_then(|s| i16::try_from(s).ok());
            io.send(&ContainerSetData {
                container_id: VarInt(window.id),
                id: 0,
                value: value.unwrap_or(-1),
            })
            .await?;
        }
        if let Some(crafter) = &window.crafter {
            switches(io, window.id, crafter).await?;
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

/// The data slots of a crafter: nine for the disabled slots, then the signal.
async fn switches(
    io: &mut Io<marker::Play>,
    id: i32,
    crafter: &CrafterScreen,
) -> Result<(), EdgeError> {
    let disabled = (0..9).map(|slot| i16::from(crafter.disabled & 1 << slot != 0));
    let values = disabled.chain([i16::from(crafter.powered)]);
    for (property, value) in (0..).zip(values) {
        io.send(&ContainerSetData {
            container_id: VarInt(id),
            id: property,
            value,
        })
        .await?;
    }
    Ok(())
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

/// The stonecutter's recipes. `ponytail:` no item sets, which a client only uses to predict
/// shift clicks on screens; the instance moves the items itself. Upgrade path: send the sets
/// of the cooking and smithing inputs when a client joins.
async fn recipes(io: &mut Io<marker::Play>, cuts: &[Cut]) -> Result<(), EdgeError> {
    let too_many = || EdgeError::Setup("too many recipes".into());
    let stonecutter = cuts
        .iter()
        .map(|cut| StonecutterRecipe {
            input: IdSet::Ids(cut.input.iter().copied().collect()),
            display: SlotDisplay::ItemStack {
                stack: template(cut.result.0, cut.result.1),
            },
        })
        .collect();
    io.send(&UpdateRecipes {
        item_sets: PrefixedVec::new(Vec::new()).map_err(|_| too_many())?,
        stonecutter: PrefixedVec::new(stonecutter).map_err(|_| too_many())?,
    })
    .await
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
