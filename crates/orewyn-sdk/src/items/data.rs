//! The values of plugins on an item, in its `minecraft:custom_data`.

use alloc::string::String;

use orewyn_shared::world::tag::{Compound, Tag};

use super::Item;
use crate::data::DataValue;

const CUSTOM: &str = "minecraft:custom_data";
const DATA: &str = "orewyn:data";

impl Item {
    /// The value that a plugin stored under `key`, or `None` when there is none.
    #[must_use]
    pub fn data(&self, key: &str) -> Option<DataValue> {
        let Some(Tag::Compound(custom)) = self.components.get(CUSTOM) else {
            return None;
        };
        let Some(Tag::Compound(data)) = custom.get(DATA) else {
            return None;
        };
        DataValue::from_tag(data.get(key)?)
    }

    /// Stores a value under `key`, `<plugin ID>/<name>`. It stays with the item, and items
    /// with different values do not stack. A plugin that writes inventories can change every
    /// item, so unlike the values of a block these are not protected from other plugins.
    #[must_use]
    pub fn with_data(mut self, key: &str, value: impl Into<DataValue>) -> Self {
        self.edit_data(|data| {
            data.insert(String::from(key), value.into().to_tag());
        });
        self
    }

    /// Removes the value under `key`.
    #[must_use]
    pub fn without_data(mut self, key: &str) -> Self {
        self.edit_data(|data| {
            data.remove(key);
        });
        self
    }

    /// Changes the values, and leaves no empty compound behind, which would keep the item
    /// from stacking with a plain one.
    fn edit_data(&mut self, edit: impl FnOnce(&mut Compound)) {
        let mut custom = match self.components.remove(CUSTOM) {
            Some(Tag::Compound(c)) => c,
            _ => Compound::new(),
        };
        let mut data = match custom.remove(DATA) {
            Some(Tag::Compound(c)) => c,
            _ => Compound::new(),
        };
        edit(&mut data);
        if !data.is_empty() {
            custom.insert(DATA.into(), Tag::Compound(data));
        }
        if !custom.is_empty() {
            self.components.insert(CUSTOM.into(), Tag::Compound(custom));
        }
    }
}
