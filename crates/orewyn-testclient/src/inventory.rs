//! The client side of an inventory or container screen.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{
    ContainerButtonClick, ContainerClick, ContainerClose, ContainerSlotStateChanged, SetBeacon,
};
use crate::protocol::generated::types::{
    ContainerInput, DataComponent, EntityDataValue, ItemStack,
};
use crate::protocol::{PrefixedVec, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::markup::markup;
use crate::tools::testclient::seen::Seen;

/// The container IDs from here up are real containers; those below are plugin menus.
pub const FIRST_CONTAINER: i32 = 101;

/// An item as the client holds it: its registry ID, count and damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack {
    /// The ID in the item registry.
    pub item: i32,
    /// How many.
    pub count: i32,
    /// The `damage` component; 0 without one.
    pub damage: i32,
}

fn stack(wire: &ItemStack) -> Option<Stack> {
    let ItemStack::Stack {
        count,
        item,
        components,
    } = wire
    else {
        return None;
    };
    let damage = components.changes.added.iter().find_map(|c| match c {
        DataComponent::Damage { value } => Some(value.0),
        _ => None,
    });
    Some(Stack {
        item: item.0,
        count: count.0,
        damage: damage.unwrap_or(0),
    })
}

/// The components of a slot beside `damage`, if it has any.
fn components((slot, wire): (usize, &ItemStack)) -> Option<(usize, String)> {
    let ItemStack::Stack { components, .. } = wire else {
        return None;
    };
    let added = components.changes.added.iter();
    let other: Vec<&DataComponent> = added
        .filter(|c| !matches!(c, DataComponent::Damage { .. }))
        .collect();
    (!other.is_empty()).then(|| (slot, format!("{other:?}")))
}

/// What a screen holds, as one packet said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// The window, 0 for the player's own inventory.
    pub window: i32,
    /// The slots that hold something.
    pub slots: Vec<(usize, Stack)>,
    /// How many slots the screen has.
    pub size: usize,
    /// The stack on the cursor.
    pub cursor: Option<Stack>,
    /// The other components of the slots that have any, as their debug text.
    pub components: Vec<(usize, String)>,
}

impl Screen {
    /// What a slot holds.
    #[must_use]
    pub fn at(&self, slot: usize) -> Option<Stack> {
        self.slots.iter().find(|s| s.0 == slot).map(|s| s.1)
    }

    /// How many of an item the screen and the cursor hold.
    #[must_use]
    pub fn total(&self, item: i32) -> i32 {
        let slots = self.slots.iter().map(|s| s.1);
        slots
            .chain(self.cursor)
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }
}

/// What happens to what lies on the ground.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dropped {
    /// An item appears or changes: its entity ID and its stack.
    Item(i32, Stack),
    /// A pickup: the entity that goes, the player's entity ID and how many.
    Taken(i32, i32, i32),
}

/// What an inventory packet shows.
pub(crate) fn seen(packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
        Clientbound::OpenScreen(s) if s.container_id.0 >= FIRST_CONTAINER => {
            Seen::ScreenOpened(s.container_id.0, s.menu.0, markup(&s.title))
        }
        Clientbound::MountScreenOpen(s) => {
            Seen::MountScreenOpened(s.container_id.0, s.inventory_columns.0, s.entity_id)
        }
        Clientbound::ContainerSetContent(c)
            if c.container_id.0 == 0 || c.container_id.0 >= FIRST_CONTAINER =>
        {
            let slots = c.items.iter().enumerate();
            Seen::Screen(Screen {
                window: c.container_id.0,
                slots: slots.filter_map(|(i, s)| Some((i, stack(s)?))).collect(),
                size: c.items.len(),
                cursor: stack(&c.carried_item),
                components: c.items.iter().enumerate().filter_map(components).collect(),
            })
        }
        Clientbound::ContainerSetData(d) if d.container_id.0 >= FIRST_CONTAINER => {
            Seen::ScreenData(d.id, d.value)
        }
        Clientbound::SetHeldSlot(s) => Seen::HeldSlot(s.slot.0),
        Clientbound::SetEntityData(d) => {
            let held = d.values.items().iter().find_map(|(_, v)| match v {
                EntityDataValue::ItemStack { value } => stack(value),
                _ => None,
            })?;
            Seen::Dropped(Dropped::Item(d.id.0, held))
        }
        Clientbound::TakeItemEntity(t) => {
            Seen::Dropped(Dropped::Taken(t.item.0, t.collector.0, t.amount.0))
        }
        Clientbound::UpdateAttributes(u) => Seen::Attributes(
            u.attributes
                .iter()
                .map(|a| {
                    (
                        a.attribute.0,
                        a.modifiers.iter().map(|m| m.amount).collect(),
                    )
                })
                .collect(),
        ),
        Clientbound::SetExperience(e) => Seen::Experience {
            progress: e.progress,
            level: e.level.0,
            total: e.total.0,
        },
        _ => return None,
    })
}

impl TestClient {
    /// Clicks a slot of a window, as a vanilla client does.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn click(
        &mut self,
        window: i32,
        slot: i16,
        button: i8,
        input: ContainerInput,
    ) -> Result<(), ClientError> {
        self.send_packet(&ContainerClick {
            container: VarInt(window),
            state_id: VarInt(0),
            slot,
            button,
            input,
            changed_slots: PrefixedVec::new(Vec::new())
                .map_err(|_| ClientError::Unexpected("changed slots".into()))?,
            carried: None,
        })
        .await
    }

    /// Presses a button of a window, such as a recipe of a stonecutter.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn click_button(&mut self, window: i32, button: i32) -> Result<(), ClientError> {
        self.send_packet(&ContainerButtonClick {
            container: VarInt(window),
            button: VarInt(button),
        })
        .await
    }

    /// Chooses the powers of the open beacon, by their IDs in the mob effect registry.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn set_beacon(
        &mut self,
        primary: Option<i32>,
        secondary: Option<i32>,
    ) -> Result<(), ClientError> {
        self.send_packet(&SetBeacon {
            primary: primary.map(VarInt),
            secondary: secondary.map(VarInt),
        })
        .await
    }

    /// Switches a slot of a crafter on or off.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn set_slot_state(
        &mut self,
        window: i32,
        slot: i32,
        enabled: bool,
    ) -> Result<(), ClientError> {
        self.send_packet(&ContainerSlotStateChanged {
            slot: VarInt(slot),
            container: VarInt(window),
            enabled,
        })
        .await
    }

    /// Closes a window, as the escape key does.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn close_window(&mut self, window: i32) -> Result<(), ClientError> {
        self.send_packet(&ContainerClose {
            container: VarInt(window),
        })
        .await
    }
}
