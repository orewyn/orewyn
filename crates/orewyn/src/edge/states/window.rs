//! The inventory screens of a client: the kernel says what they hold, and the edge sends it.

mod beacon;
mod crafter;
mod enchanting;
mod timers;

use crate::model::Experience;
use crate::model::item::{Cut, Ingredient, Stonecutter, Window};
use crate::protocol::generated::play::clientbound::{
    ContainerClose, ContainerSetContent, ContainerSetData, OpenScreen, SetExperience, SetHeldSlot,
    UpdateRecipes,
};
use crate::protocol::generated::types::{
    ComponentPatch, ItemStack as Wire, ItemStackTemplate, RecipePropertySet, SlotDisplay,
    StonecutterRecipe,
};
use crate::protocol::{IdSet, Identifier, Patch, PrefixedVec, VarInt, marker};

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
        if self.open != Some(window.id) {
            // The client filters this list by what it puts in a stonecutter.
            if let Some(cutter) = &window.stonecutter {
                recipes(io, &cutter.recipes, None).await?;
            }
            // And lets only what these sets name into a smithing table.
            if let Some(sets) = &window.smithing {
                recipes(io, &[], Some(sets)).await?;
            }
            io.send(&OpenScreen {
                container_id: VarInt(window.id),
                menu: menu_id(codec, menu)?,
                title: component(&window.title)?,
            })
            .await?;
            self.open = Some(window.id);
            self.shown = None;
        }
        // A burning furnace and a brewing stand change their timers each tick and its items seldom.
        let same = self
            .shown
            .as_ref()
            .is_some_and(|w| w.slots == window.slots && w.cursor == window.cursor);
        let mut items = items;
        items.extend(preview);
        if !same || window.timers.is_none() {
            self.contents(io, window.id, items, cursor).await?;
        }
        if let Some(times) = window.timers {
            timers::send(io, window.id, times).await?;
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
        if let Some(screen) = &window.crafter {
            crafter::send(io, window.id, screen).await?;
        }
        if let Some(beacon) = window.beacon {
            beacon::send(io, window.id, beacon).await?;
        }
        if let Some(screen) = window.enchanting {
            enchanting::send(io, window.id, screen).await?;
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

/// The stonecutter's recipes or the smithing table's item sets; each screen gets its own as
/// it opens. `ponytail:` no furnace sets, which a client only uses to predict shift clicks,
/// and no components on a stonecutter's results. Upgrade path: send all of them when a
/// client joins and after an edit.
async fn recipes(
    io: &mut Io<marker::Play>,
    cuts: &[Cut],
    smithing: Option<&[Ingredient; 3]>,
) -> Result<(), EdgeError> {
    let too_many = || EdgeError::Setup("too many recipes".into());
    let stonecutter = cuts
        .iter()
        .map(|cut| StonecutterRecipe {
            input: IdSet::Ids(cut.input.iter().copied().collect()),
            display: SlotDisplay::ItemStack {
                stack: template(cut.result.kind.id, cut.result.count),
            },
        })
        .collect();
    let names = ["smithing_template", "smithing_base", "smithing_addition"];
    let sets = smithing.into_iter().flat_map(|sets| names.iter().zip(sets));
    let item_sets = sets
        .map(|(name, items)| {
            Ok(RecipePropertySet {
                key: Identifier::new(&format!("minecraft:{name}"))
                    .map_err(|_| EdgeError::Setup("a set name is no ID".into()))?,
                items: PrefixedVec::new(items.iter().copied().map(VarInt).collect())
                    .map_err(|_| too_many())?,
            })
        })
        .collect::<Result<Vec<_>, EdgeError>>()?;
    io.send(&UpdateRecipes {
        item_sets: PrefixedVec::new(item_sets).map_err(|_| too_many())?,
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
