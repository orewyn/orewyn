//! The syntax: `items[test|test,!test]`, and the compound form of a predicate inside another.

use crate::model::command::{end_at, snbt_tag};
use crate::model::identifier::full_id;
use crate::wire::{Nbt, NbtCompound};

use super::collection::{Range, compound};
use super::{ComponentRefusal, ItemPredicate, PredicateData, Test, sets, sub};

/// The longest predicate.
const MAX_TEXT: usize = 32 * 1024;

/// The test of `name=value`.
fn exact(name: &str, value: &Nbt, data: &dyn PredicateData) -> Result<Test, String> {
    if name == "minecraft:count" {
        return Range::parse(value).map(Test::Count);
    }
    if name == "minecraft:custom_data" {
        return sub::custom_data(value).map(|v| Test::Is(name.to_owned(), v));
    }
    match data.component(name, value) {
        Ok(stored) => Ok(Test::Is(name.to_owned(), stored)),
        Err(ComponentRefusal::Unknown) => Err(format!("Unknown item component '{name}'")),
        Err(ComponentRefusal::Malformed) => Err(format!("Malformed '{name}' component")),
    }
}

/// The test of `name` alone.
fn has(name: &str, data: &dyn PredicateData) -> Result<Test, String> {
    if name == "minecraft:count" {
        Ok(Test::Any)
    } else if data.exists("data_component_type", name) {
        Ok(Test::Has(name.to_owned()))
    } else {
        Err(format!("Unknown item component '{name}'"))
    }
}

/// One term, `[!]name[=value|~value]`, and what follows it.
fn term<'a>(rest: &'a str, data: &dyn PredicateData) -> Result<((bool, Test), &'a str), String> {
    let (not, rest) = rest
        .strip_prefix('!')
        .map_or((false, rest), |r| (true, r.trim_start()));
    let at = rest
        .find(['=', '~', ',', '|', ']'])
        .ok_or("Expected ']' after the item predicate")?;
    let (name, rest) = rest.split_at(at);
    let name = full_id(name.trim());
    let mark = rest.chars().next().filter(|c| matches!(c, '=' | '~'));
    let Some(mark) = mark else {
        return Ok(((not, has(&name, data)?), rest));
    };
    let rest = rest.get(1..).unwrap_or_default().trim_start();
    let end = end_at(rest, |c| matches!(c, ',' | '|' | ']'));
    let (value, rest) = rest.split_at(end);
    let value = value.trim();
    let value = snbt_tag(value).ok_or_else(|| format!("not SNBT: {value}"))?;
    let test = if mark == '=' {
        exact(&name, &value, data)?
    } else {
        sub::named(&name, &value, data)?
    };
    Ok(((not, test), rest))
}

/// The items before the bracket: `*`, `#tag` or an ID.
fn items(head: &str, data: &dyn PredicateData) -> Result<Option<Vec<String>>, String> {
    if head == "*" {
        return Ok(None);
    }
    sets::set(&Nbt::String(head.to_owned()), "item", data).map(Some)
}

pub(super) fn predicate(text: &str, data: &dyn PredicateData) -> Result<ItemPredicate, String> {
    if text.len() > MAX_TEXT {
        return Err("an item predicate is at most 32 KiB".to_owned());
    }
    let at = text.find('[').unwrap_or(text.len());
    let (head, list) = text.split_at(at);
    let mut out = ItemPredicate {
        items: items(head.trim(), data)?,
        tests: Vec::new(),
    };
    let Some(mut rest) = list.strip_prefix('[').map(str::trim_start) else {
        return Ok(out);
    };
    let mut any = Vec::new();
    while !rest.starts_with(']') {
        let (one, tail) = term(rest, data)?;
        any.push(one);
        let tail = tail.trim_start();
        let mark = tail.chars().next();
        rest = tail.get(1..).unwrap_or_default().trim_start();
        if matches!(mark, Some(',' | '|')) && rest.starts_with(']') {
            return Err("Expected an item predicate test".to_owned());
        }
        match mark {
            Some('|') => {}
            Some(',') => out.tests.push(std::mem::take(&mut any)),
            Some(']') => {
                rest = tail;
                break;
            }
            _ => return Err("Expected ']' after the item predicate".to_owned()),
        }
    }
    if !any.is_empty() {
        out.tests.push(any);
    }
    if rest.trim_end() == "]" {
        Ok(out)
    } else {
        Err("Expected nothing after the item predicate".to_owned())
    }
}

/// `{items, count, components, predicates}`, as a container or a bundle tests its items.
pub(super) fn inner(of: &NbtCompound, data: &dyn PredicateData) -> Result<ItemPredicate, String> {
    let entries = |key| match of.get(key) {
        Some(value) => compound(value).map(|c| c.iter().collect::<Vec<_>>()),
        None => Ok(Vec::new()),
    };
    let mut tests = Vec::new();
    if let Some(count) = of.get("count") {
        tests.push(Test::Count(Range::parse(count)?));
    }
    for (name, value) in entries("components")? {
        tests.push(exact(&full_id(name), value, data)?);
    }
    for (name, value) in entries("predicates")? {
        tests.push(sub::named(&full_id(name), value, data)?);
    }
    Ok(ItemPredicate {
        items: sets::field(of, "items", "item", data)?,
        tests: tests.into_iter().map(|t| vec![(false, t)]).collect(),
    })
}
