//! The components that vanilla has no packet codec of its own for: the client gets the value
//! as the save codec writes it. [`limits`](crate::edge::components::limits) checks it.

use crate::protocol::Nbt;

use crate::edge::components::form::Form;
use crate::edge::components::registries::Registries;

/// A value that is stored as it is sent.
pub(crate) struct Raw;

impl Form<Nbt> for Raw {
    fn load(&self, nbt: &Nbt, _: &Registries) -> Option<Nbt> {
        Some(nbt.clone())
    }

    fn save(&self, value: &Nbt, _: &Registries) -> Option<Nbt> {
        Some(value.clone())
    }
}
