//! Items inside items, and what else a container keeps.

use crate::protocol::generated::types::{
    BeeOccupant, ItemStackTemplate, PotDecorations, TypedEntityData,
};
use crate::protocol::{Nbt, NbtCompound, VarInt};

use crate::edge::components::form::{Field, Form, Opt, Or, Req, Std, Stored, record};
use crate::edge::components::patch::{load_patch, save_patch};
use crate::edge::components::refs::Entry;
use crate::edge::components::registries::Registries;

/// `{id, count, components}`, or only the item's name.
impl Stored for ItemStackTemplate {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
        let item = Entry("item");
        let none = NbtCompound::new();
        let (id, count, components) = match nbt.as_compound() {
            Some(c) => (
                item.load(c.get("id")?, regs)?,
                Or(VarInt(1), Std).take(c, "count", regs)?,
                c.get("components")
                    .and_then(Nbt::as_compound)
                    .unwrap_or(&none),
            ),
            None => (item.load(nbt, regs)?, VarInt(1), &none),
        };
        Some(Self {
            item: id,
            count,
            components: load_patch(components, regs),
        })
    }

    fn save(&self, regs: &Registries) -> Option<Nbt> {
        let mut c = NbtCompound::new();
        c.insert("id", Entry("item").save(&self.item, regs)?);
        Or(VarInt(1), Std).put(&mut c, "count", &self.count, regs)?;
        let components = save_patch(&self.components, regs);
        if components.iter().next().is_some() {
            c.insert("components", Nbt::Compound(components));
        }
        Some(Nbt::Compound(c))
    }
}

record!(PotDecorations {
    back: Opt(Std),
    left: Opt(Std),
    right: Opt(Std),
    front: Opt(Std),
});

/// Saved data with the name of its entity or block entity type beside it.
pub(crate) struct Typed(pub &'static str);

impl Form<TypedEntityData> for Typed {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<TypedEntityData> {
        let mut data = nbt.as_compound()?.clone();
        let type_id = Entry(self.0).load(&data.remove("id")?, regs)?;
        Some(TypedEntityData { type_id, data })
    }

    fn save(&self, value: &TypedEntityData, regs: &Registries) -> Option<Nbt> {
        let mut data = NbtCompound::new();
        data.insert("id", Entry(self.0).save(&value.type_id, regs)?);
        for (key, entry) in value.data.iter() {
            if key != "id" {
                data.insert(key, entry.clone());
            }
        }
        Some(Nbt::Compound(data))
    }
}

record!(BeeOccupant {
    entity_data: Req(Typed("entity_type")),
    ticks_in_hive: Req(Std),
    min_ticks_in_hive: Req(Std),
});
