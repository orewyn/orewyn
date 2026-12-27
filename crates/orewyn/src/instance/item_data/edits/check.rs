//! What a plugin's recipe must be. Vanilla's data is trusted; a plugin's is not.

use crate::model::item::ItemTable;
use crate::storage::anvil::VanillaContainers;
use anyhow::{Context as _, ensure};
use serde_json::Value;

use crate::instance::item_data::Tags;
use crate::instance::item_data::load::Built;
use crate::instance::item_data::recipes::Reader;

/// The most experience that one use of a cooking recipe is worth; vanilla's is at most 2.
const MAX_EXPERIENCE: f64 = 100.0;
/// The longest recipe ID.
const MAX_ID: usize = 128;

/// Whether `part` is safe as a part of an ID, and so of a file path.
fn plain(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

pub(super) fn id(id: &str) -> Result<(), String> {
    let fine = id.len() <= MAX_ID
        && id
            .split_once(':')
            .is_some_and(|(space, path)| plain(space) && path.split('/').all(plain));
    if fine {
        Ok(())
    } else {
        Err(format!("`{id}` is no recipe ID such as `my_plugin:key`"))
    }
}

/// One item ID or `#tag`, or a list of at most 64 of them.
fn ingredient(items: &ItemTable, value: Option<&Value>) -> anyhow::Result<()> {
    let value = value.context("an ingredient is missing")?;
    let entries = value
        .as_array()
        .map_or_else(|| vec![value], |a| a.iter().collect());
    ensure!(
        (1..=64).contains(&entries.len()),
        "1 to 64 items in a place"
    );
    for entry in entries {
        let name = entry.as_str().context("an ingredient is no string")?;
        match name.strip_prefix('#') {
            // The name of a tag becomes a file path.
            Some(tag) => ensure!(id(tag).is_ok(), "`{name}` is no tag"),
            None => ensure!(items.get(name).is_some(), "unknown item `{name}`"),
        }
    }
    Ok(())
}

fn result(items: &ItemTable, recipe: &Value) -> anyhow::Result<()> {
    let result = recipe.get("result").context("no result")?;
    let name = result.get("id").and_then(Value::as_str);
    let name = name.context("a result has no `id`")?;
    let kind = items.get(name);
    let kind = kind.with_context(|| format!("unknown item `{name}`"))?;
    let count = result.get("count").map_or(Some(1), Value::as_u64);
    ensure!(
        count.is_some_and(|c| c >= 1 && c <= u64::from(kind.max_stack)),
        "a count of 1 to {}",
        kind.max_stack
    );
    let components = result.get("components");
    ensure!(
        components.is_none_or(Value::is_object),
        "`components` is an object"
    );
    Ok(())
}

fn pattern(items: &ItemTable, recipe: &Value) -> anyhow::Result<()> {
    let rows = recipe.get("pattern").and_then(Value::as_array);
    let rows = rows.context("no pattern")?;
    ensure!((1..=3).contains(&rows.len()), "1 to 3 rows");
    let key = recipe.get("key").context("no key")?;
    let mut letters = 0;
    for row in rows {
        let row = row.as_str().context("a row is no string")?;
        ensure!(
            (1..=3).contains(&row.chars().count()),
            "1 to 3 places in a row"
        );
        for letter in row.chars().filter(|c| *c != ' ') {
            ingredient(items, key.get(letter.to_string()))?;
            letters += 1;
        }
    }
    ensure!(letters > 0, "the pattern is empty");
    Ok(())
}

/// The most entries of one ingredient of a recipe of a pack.
const MAX_CHOICES: usize = 64;

/// Whether a recipe of a pack has the shape of one of vanilla. A pack's is not trusted,
/// and a huge one would fill the memory when it is built.
pub(in crate::instance::item_data) fn bounds(recipe: &Value) -> anyhow::Result<()> {
    let list = |key| recipe.get(key).and_then(Value::as_array);
    let rows = list("pattern");
    let narrow = |r: &Value| r.as_str().is_some_and(|r| r.chars().count() <= 3);
    ensure!(
        rows.is_none_or(|r| r.len() <= 3 && r.iter().all(narrow)),
        "at most 3 rows of 3 places"
    );
    let ingredients = list("ingredients");
    ensure!(
        ingredients.is_none_or(|i| i.len() <= 9),
        "at most 9 ingredients"
    );
    let keys = recipe.get("key").and_then(Value::as_object);
    let places = keys.into_iter().flat_map(|k| k.values());
    let places = places.chain(ingredients.into_iter().flatten());
    let single = recipe.as_object().into_iter().flatten();
    let places = places.chain(single.map(|(_, v)| v));
    let few = |v: &Value| v.as_array().is_none_or(|a| a.len() <= MAX_CHOICES);
    ensure!(
        places.into_iter().all(few),
        "at most {MAX_CHOICES} items in a place"
    );
    let experience = recipe.get("experience").map_or(Some(0.0), Value::as_f64);
    ensure!(
        experience.is_some_and(|e| (0.0..=MAX_EXPERIENCE).contains(&e)),
        "an `experience` of 0 to {MAX_EXPERIENCE}"
    );
    Ok(())
}

pub(super) fn recipe(items: &ItemTable, tags: &Tags<'_>, recipe: &Value) -> anyhow::Result<()> {
    let kind = recipe.get("type").and_then(Value::as_str);
    match kind.context("a recipe has no type")? {
        "minecraft:crafting_shaped" => pattern(items, recipe)?,
        "minecraft:crafting_shapeless" => {
            let all = recipe.get("ingredients").and_then(Value::as_array);
            let all = all.context("no ingredients")?;
            ensure!((1..=9).contains(&all.len()), "1 to 9 ingredients");
            for one in all {
                ingredient(items, Some(one))?;
            }
        }
        "minecraft:smelting"
        | "minecraft:blasting"
        | "minecraft:smoking"
        | "minecraft:campfire_cooking"
        | "minecraft:stonecutting" => {
            ingredient(items, recipe.get("ingredient"))?;
            let time = recipe.get("cookingtime").map_or(Some(1), Value::as_u64);
            ensure!(
                time.is_some_and(|t| (1..=32_767).contains(&t)),
                "a `cookingtime` of 1 to 32767 ticks"
            );
            // Orbs are spawned for what a player takes, so it is bounded.
            let experience = recipe.get("experience").map_or(Some(0.0), Value::as_f64);
            ensure!(
                experience.is_some_and(|e| (0.0..=MAX_EXPERIENCE).contains(&e)),
                "an `experience` of 0 to {MAX_EXPERIENCE}"
            );
        }
        "minecraft:smithing_transform" => {
            for key in ["template", "base", "addition"] {
                ingredient(items, recipe.get(key))?;
            }
        }
        other => anyhow::bail!("plugins cannot add a recipe of the type `{other}`"),
    }
    result(items, recipe)?;
    // Reading it finds what is left, such as a tag that does not exist.
    let reader = Reader {
        items,
        tags,
        format: &VanillaContainers,
    };
    reader.add(&mut Built::default(), "check:recipe", recipe, true)
}
