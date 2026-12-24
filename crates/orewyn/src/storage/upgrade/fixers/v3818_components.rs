//! 1.20.5: an item's `tag` becomes typed data components; what no component takes
//! stays in `minecraft:custom_data`.

mod block_entity;
mod books;
mod display;
mod items;
mod modifiers;

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    ensure_namespaced, int_at, rename_key, str_at,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(3818, "item data components")
};

/// A stack while its tag is taken apart.
struct Stack {
    id: String,
    tag: NbtCompound,
    components: NbtCompound,
}

impl Stack {
    fn take(&mut self, key: &str) -> Option<Nbt> {
        self.tag.remove(key)
    }

    fn set(&mut self, component: &str, value: Nbt) {
        self.components.insert(component, value);
    }

    /// Makes the tag entry `key` the component, unchanged.
    fn move_to(&mut self, key: &str, component: &str) {
        if let Some(value) = self.take(key) {
            self.set(component, value);
        }
    }

    fn is(&self, ids: &[&str]) -> bool {
        ids.contains(&self.id.as_str())
    }

    /// Changes the compound at `key` of the tag, and drops it if that empties it.
    fn sub_tag(&mut self, key: &str, f: impl FnOnce(&mut Self, &mut NbtCompound)) {
        let Some(Nbt::Compound(mut inner)) = self.tag.get(key).cloned() else {
            return;
        };
        f(self, &mut inner);
        if inner.iter().next().is_none() {
            self.tag.remove(key);
        } else {
            self.tag.insert(key, Nbt::Compound(inner));
        }
    }
}

/// Moves the entries `from` of `c` into a new compound under the names `to`.
fn pick<'a>(c: &mut NbtCompound, keys: &[(&str, &'a str)]) -> Vec<(&'a str, Nbt)> {
    keys.iter()
        .filter_map(|(from, to)| Some((*to, c.remove(from)?)))
        .collect()
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    let (Some(id), Some(count)) = (str_at(c, "id"), int_at(c, "Count")) else {
        return Ok(());
    };
    let mut stack = Stack {
        id: ensure_namespaced(id),
        tag: match c.remove("tag") {
            Some(Nbt::Compound(tag)) => tag,
            _ => NbtCompound::new(),
        },
        components: NbtCompound::new(),
    };
    fix(&mut stack);
    c.remove("Count");
    let mut out = NbtCompound::new()
        .with("id", Nbt::String(stack.id))
        .with("count", Nbt::Int(count));
    if stack.tag.iter().next().is_some() {
        stack
            .components
            .insert("minecraft:custom_data", Nbt::Compound(stack.tag));
    }
    if stack.components.iter().next().is_some() {
        out.insert("components", Nbt::Compound(stack.components));
    }
    for (key, value) in c.iter() {
        if key != "id" {
            out.insert(key, value.clone());
        }
    }
    *c = out;
    Ok(())
}

fn fix(stack: &mut Stack) {
    let hide = stack
        .take("HideFlags")
        .as_ref()
        .and_then(crate::storage::upgrade::block_entities::util::number)
        .unwrap_or(0);
    let hide = |bit: i64| hide & bit != 0;
    for (key, component) in [
        ("Damage", "minecraft:damage"),
        ("RepairCost", "minecraft:repair_cost"),
    ] {
        if let Some(value) = stack.take(key)
            && value != Nbt::Int(0)
        {
            stack.set(component, value);
        }
    }
    stack.move_to("CustomModelData", "minecraft:custom_model_data");
    if let Some(state) = stack.take("BlockStateTag") {
        stack.set("minecraft:block_state", display::block_state(state));
    }
    stack.move_to("EntityTag", "minecraft:entity_data");
    stack.sub_tag("BlockEntityTag", block_entity::fix);
    stack.move_to("BlockEntityTag", "minecraft:block_entity_data");
    modifiers::fix(stack, hide);
    items::fix(stack);
}

/// Renames the entries of an explosion and names its shape.
fn explosion(mut c: NbtCompound) -> NbtCompound {
    let shape = match int_at(&c, "Type") {
        Some(1) => "large_ball",
        Some(2) => "star",
        Some(3) => "creeper",
        Some(4) => "burst",
        _ => "small_ball",
    };
    c.insert("shape", Nbt::String(shape.to_owned()));
    c.remove("Type");
    for (from, to) in [
        ("Colors", "colors"),
        ("FadeColors", "fade_colors"),
        ("Trail", "has_trail"),
        ("Flicker", "has_twinkle"),
    ] {
        rename_key(&mut c, from, to);
    }
    c
}

#[cfg(test)]
mod tests;
