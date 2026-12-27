//! An item as a command writes it: `name[component=value,!component]`.

use crate::model::command::{end_at, snbt_tag};
use crate::model::statistics::full_id;
use crate::wire::{Encode, Nbt, NbtCompound};

use super::{ComponentRefusal, ComponentRules, ItemData, ItemStack, keeps_components};

impl ItemData {
    /// One of the item that `text` writes.
    ///
    /// # Errors
    ///
    /// What to tell the sender of the command.
    pub fn written(
        &self,
        text: &str,
        rules: Option<&dyn ComponentRules>,
    ) -> Result<ItemStack, String> {
        let at = text.find('[').unwrap_or(text.len());
        let (name, list) = text.split_at_checked(at).unwrap_or((text, ""));
        let unknown = || format!("Unknown item '{name}'");
        let kind = self.table.get(name).ok_or_else(unknown)?;
        let components = components(list, rules)?;
        if components.iter().next().is_none() {
            return ItemStack::new(kind, 1).ok_or_else(unknown);
        }
        let mut item = NbtCompound::new();
        item.insert("id", Nbt::String((*kind.name).to_owned()));
        item.insert("components", Nbt::Compound(components));
        let mut bytes = Vec::new();
        item.encode(&mut bytes);
        let format = self.format.as_ref();
        let stack = format.and_then(|f| f.read_stack(&self.table, &bytes));
        let stack = stack.ok_or_else(|| "This instance keeps no item components".to_owned())?;
        if keeps_components(&stack.components) {
            Ok(stack)
        } else {
            Err("The item components are too large or nest too deep".to_owned())
        }
    }
}

/// The `components` compound of `[...]`; `list` is empty where an item writes none.
fn components(list: &str, rules: Option<&dyn ComponentRules>) -> Result<NbtCompound, String> {
    let mut out = NbtCompound::new();
    let Some(inside) = list.strip_prefix('[') else {
        return Ok(out);
    };
    let unclosed = || "Expected ']' after the item components".to_owned();
    let mut rest = inside.trim_start();
    while !rest.starts_with(']') {
        let end = end_at(rest, |c| c == ',' || c == ']');
        let (entry, tail) = rest.split_at_checked(end).ok_or_else(unclosed)?;
        if tail.is_empty() {
            return Err(unclosed());
        }
        component(&mut out, entry.trim(), rules)?;
        rest = tail.strip_prefix(',').unwrap_or(tail).trim_start();
    }
    if rest == "]" {
        Ok(out)
    } else {
        Err("Expected whitespace to end one argument, but found trailing data".to_owned())
    }
}

/// Adds `name=value` or `!name` to the components.
fn component(
    out: &mut NbtCompound,
    entry: &str,
    rules: Option<&dyn ComponentRules>,
) -> Result<(), String> {
    let (removed, entry) = match entry.strip_prefix('!') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, entry),
    };
    let (name, value) = match entry.split_once('=') {
        Some((name, value)) if !removed => (name.trim_end(), Some(value.trim_start())),
        None if removed => (entry, None),
        _ => return Err(format!("Expected a value for item component '{entry}'")),
    };
    let name = full_id(name);
    if out.get(&name).is_some() || out.get(&format!("!{name}")).is_some() {
        return Err(format!(
            "Item component '{name}' was repeated, but only one value can be specified"
        ));
    }
    let empty = Nbt::Compound(NbtCompound::new());
    let malformed = || format!("Malformed '{name}' component");
    let written = match value {
        Some(text) => snbt_tag(text).ok_or_else(malformed)?,
        None => empty.clone(),
    };
    let stored = match rules.map(|r| r.read(&name, &written)) {
        Some(Err(ComponentRefusal::Unknown)) => {
            return Err(format!("Unknown item component '{name}'"));
        }
        // A removed one is only checked by its name.
        _ if removed => {
            out.insert(format!("!{name}"), empty);
            return Ok(());
        }
        Some(Err(ComponentRefusal::Malformed)) => return Err(malformed()),
        Some(Ok(stored)) => stored,
        None => written,
    };
    out.insert(name, stored);
    Ok(())
}
