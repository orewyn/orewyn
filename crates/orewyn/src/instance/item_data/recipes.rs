//! The crafting, cooking and stonecutting recipes of the data. A type that is neither built
//! nor listed in [`LATER`] is an error, so a new Minecraft version cannot add one unseen.

use std::sync::Arc;

use std::path::Path;

use crate::model::item::{
    Book, Cooking, CookingKind, Cut, Ingredient, ItemTable, Recipes, Shaped, Shapeless,
};
use anyhow::Context as _;
use serde_json::Value;

use super::book::Groups;
use super::{Tags, json};

/// The recipe types that are not built, with the milestone that builds each.
const LATER: [(&str, &str); 3] = [
    // A larger map needs the saved data of maps.
    ("minecraft:crafting_special_mapextending", "0.5.2"),
    ("minecraft:smithing_transform", "0.5.0"),
    ("minecraft:smithing_trim", "0.5.0"),
];

/// The folders of recipes that are not read, with the milestone that builds each.
const LATER_FOLDERS: [(&str, &str); 1] = [("brewing", "0.5.0")];

pub(super) struct Reader<'a> {
    pub(super) items: &'a ItemTable,
    tags: &'a Tags,
}

impl Reader<'_> {
    pub(super) fn ingredient(&self, value: &Value) -> anyhow::Result<Ingredient> {
        let names = self.tags.expand(value)?;
        Ok(names
            .iter()
            .filter_map(|n| Some(self.items.get(n)?.id))
            .collect())
    }

    pub(super) fn result(&self, recipe: &Value) -> anyhow::Result<(i32, u8)> {
        let result = recipe.get("result").context("no result")?;
        let name = result.get("id").and_then(Value::as_str);
        let item = self.items.get(name.context("a result has no ID")?);
        let count = result.get("count").and_then(Value::as_u64).unwrap_or(1);
        Ok((item.context("an unknown result")?.id, u8::try_from(count)?))
    }

    pub(super) fn shaped(&self, recipe: &Value) -> anyhow::Result<Shaped> {
        let key = recipe.get("key").context("no key")?;
        let rows = recipe.get("pattern").and_then(Value::as_array);
        let rows: Vec<&str> = rows
            .context("no pattern")?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let width = rows.first().map_or(0, |r| r.chars().count());
        let pattern = rows
            .iter()
            .flat_map(|r| r.chars())
            .map(|c| match c {
                ' ' => Ok(None),
                c => {
                    let value = key.get(c.to_string()).context("a letter without a key")?;
                    self.ingredient(value).map(Some)
                }
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Shaped {
            width,
            pattern,
            result: self.result(recipe)?,
        })
    }

    pub(super) fn shapeless(&self, recipe: &Value) -> anyhow::Result<Shapeless> {
        let list = recipe.get("ingredients").and_then(Value::as_array);
        let ingredients = list.context("no ingredients")?.iter();
        Ok(Shapeless {
            ingredients: ingredients
                .map(|i| self.ingredient(i))
                .collect::<anyhow::Result<_>>()?,
            result: self.result(recipe)?,
        })
    }

    fn cooking(
        &self,
        out: &mut Recipes,
        kind: CookingKind,
        name: &str,
        recipe: &Value,
    ) -> anyhow::Result<()> {
        let default = if kind == CookingKind::Smelting {
            200
        } else {
            100
        };
        let time = recipe.get("cookingtime").and_then(Value::as_u64);
        let cooking = Cooking {
            recipe: format!("minecraft:{name}").into(),
            result: self.result(recipe)?.0,
            time: u16::try_from(time.unwrap_or(default))?,
        };
        let experience = recipe.get("experience").and_then(Value::as_f64);
        #[expect(clippy::cast_possible_truncation, reason = "vanilla reads a float")]
        out.experience.insert(
            Arc::clone(&cooking.recipe),
            experience.unwrap_or(0.0) as f32,
        );
        let input = recipe.get("ingredient").context("no ingredient")?;
        for item in self.ingredient(input)? {
            out.cooking.insert((kind, item), cooking.clone());
        }
        Ok(())
    }

    fn cut(&self, recipe: &Value) -> anyhow::Result<Cut> {
        let input = recipe.get("ingredient").context("no ingredient")?;
        Ok(Cut {
            input: self.ingredient(input)?,
            result: self.result(recipe)?,
        })
    }

    /// Adds one recipe.
    fn add(&self, out: &mut Recipes, name: &str, recipe: &Value) -> anyhow::Result<()> {
        let kind = recipe.get("type").and_then(Value::as_str);
        let cooking = match kind.context("a recipe has no type")? {
            "minecraft:crafting_shaped" => {
                out.shaped.push(self.shaped(recipe)?);
                return Ok(());
            }
            "minecraft:crafting_shapeless" => {
                out.shapeless.push(self.shapeless(recipe)?);
                return Ok(());
            }
            "minecraft:smelting" => CookingKind::Smelting,
            "minecraft:blasting" => CookingKind::Blasting,
            "minecraft:smoking" => CookingKind::Smoking,
            "minecraft:campfire_cooking" => CookingKind::Campfire,
            other if LATER.iter().any(|l| l.0 == other) => return Ok(()),
            other => {
                out.special.push(self.special(other, recipe)?);
                return Ok(());
            }
        };
        self.cooking(out, cooking, name, recipe)
    }
}

pub(super) fn load(version: &Path, items: &ItemTable, tags: &Tags) -> anyhow::Result<Recipes> {
    let dir = version.join("data/minecraft/recipe");
    let mut files = std::fs::read_dir(&dir)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", dir.display()))?
        .map(|e| Ok(e?.path()))
        .collect::<anyhow::Result<Vec<_>>>()?;
    for folder in files.iter().filter(|f| f.is_dir()) {
        let name = folder.file_name().and_then(|n| n.to_str());
        anyhow::ensure!(
            LATER_FOLDERS.iter().any(|(later, _)| name == Some(later)),
            "{}: a folder of recipes that is neither read nor listed",
            folder.display()
        );
    }
    files.retain(|f| f.extension().is_some_and(|e| e == "json"));
    // The order of the names, so that two recipes of one pattern always give the same one.
    files.sort();
    let reader = Reader { items, tags };
    let mut out = Recipes::default();
    let mut cuts = Vec::new();
    let mut book = Vec::new();
    let mut groups = Groups::default();
    for file in files {
        let recipe = json(&file)?;
        let name = file
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let what = || file.display().to_string();
        book.extend(reader.book(&mut groups, name, &recipe).with_context(what)?);
        if recipe.get("type").and_then(Value::as_str) == Some("minecraft:stonecutting") {
            cuts.push(reader.cut(&recipe).with_context(what)?);
        } else {
            reader.add(&mut out, name, &recipe).with_context(what)?;
        }
    }
    out.cutting = cuts.into();
    out.book = Book::new(book);
    Ok(out)
}
