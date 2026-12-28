//! The slots that `/item` names, of any entity.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::item_slots;

use crate::answer::Answer;
use crate::error::Error;
use crate::items::Item;

/// The sender of the answers.
pub(crate) const SLOTS_SENDER: &str = "host:inventory";

/// Every slot of an entity, by the names of `/item`, such as `armor.head`, `container.4`,
/// `enderchest.0` or `player.cursor`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemSlots {
    slots: Vec<(u8, Option<Item>)>,
}

impl ItemSlots {
    /// What the slot `name` holds: `None` when the entity has no such slot, `Some(None)` when
    /// it is empty. The other names of a slot work too, such as `hotbar.2` for `container.2`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Option<&Item>> {
        let number = item_slots::number(name)?;
        let found = self.slots.iter().find(|(n, _)| *n == number);
        found.map(|(_, item)| item.as_ref())
    }

    /// Each slot that the entity has, with what is in it. A slot with two names, such as
    /// `container.2` and `hotbar.2`, comes once, as `container.`.
    pub fn iter(&self) -> impl Iterator<Item = (String, Option<&Item>)> {
        self.slots
            .iter()
            .filter_map(|(n, item)| Some((item_slots::name(*n)?, item.as_ref())))
    }
}

/// The slots of an answer, or why there are none.
fn slots(bytes: &[u8]) -> Result<ItemSlots, Error> {
    let bad = || Error::new("the instance sent item slots that do not read");
    let (&status, rest) = bytes.split_first().ok_or_else(bad)?;
    if status != 0 {
        return Err(Error::new(String::from_utf8_lossy(rest)));
    }
    let slots = crate::items::entries(rest)?;
    Ok(ItemSlots { slots })
}

pub(crate) fn slots_reply(ticket: u64, bytes: &[u8]) -> Answer<ItemSlots> {
    Answer::new(ticket, slots(bytes))
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::ToString;

    use crate::Uuid;
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::items::{Item, packed};
    use crate::world::host::inventory::{read, write};

    impl Ctx {
        /// Asks for every slot that `/item` names of the entity with `uuid`. It can be a
        /// player, a mob, an item entity, a cart, a boat, an armor stand or an item frame.
        /// The answer arrives at `#[orewyn::item_slots_read]` with the number that this returns. Needs
        /// `host:inventory/read`.
        ///
        /// # Errors
        ///
        /// When too much is asked in this tick: a read counts with the changes of inventories.
        pub fn fetch_item_slots(&mut self, uuid: Uuid) -> Result<Ticket, Error> {
            Ok(Ticket(read::slots(&uuid.to_string())?))
        }

        /// Puts an item in a slot of the entity with `uuid`, or empties it with `None`, at
        /// the end of the tick. It overwrites what is there. An entity that is gone, or that
        /// has no such slot, is left alone, and the instance logs it. Needs
        /// `host:inventory/write`.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn pocket(ctx: &mut Ctx, player: orewyn::Uuid) -> Result<(), Error> {
        ///     let pearl = Item::new("ender_pearl").count(16);
        ///     ctx.set_item_slot(player, "enderchest.0", Some(&pearl))?;
        ///     ctx.set_item_slot(player, "player.cursor", None)
        /// }
        /// # let _ = pocket;
        /// ```
        ///
        /// # Errors
        ///
        /// When `/item` has no slot of that name, or the item does not exist or passes its
        /// limit.
        pub fn set_item_slot(
            &mut self,
            uuid: Uuid,
            slot: &str,
            item: Option<&Item>,
        ) -> Result<(), Error> {
            let number = orewyn_shared::world::item_slots::number(slot)
                .ok_or_else(|| Error::new("no item slot has this name"))?;
            Ok(write::set_slot(
                &uuid.to_string(),
                &packed([(number, item)])?,
            )?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_gives_each_slot_by_its_names() {
        let item = Item::new("minecraft:stone").count(3);
        let mut bytes = alloc::vec![0];
        bytes.extend(crate::items::packed([(2, Some(&item)), (103, None)]).unwrap_or_default());
        let read = slots(&bytes).unwrap_or_default();
        assert_eq!(read.get("hotbar.2"), Some(Some(&item)));
        assert_eq!(read.get("armor.head"), Some(None));
        assert_eq!(read.get("saddle"), None);
        let names: Vec<_> = read.iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["container.2", "armor.head"]);
    }
}
