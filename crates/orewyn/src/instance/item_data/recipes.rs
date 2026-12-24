//! The crafting, cooking and stonecutting recipes of the data. A type that is neither built
//! nor listed in [`LATER`] is an error, so a new Minecraft version cannot add one unseen.

use std::sync::Arc;

use std::path::Path;

use crate::model::item::{
    Book, ContainerFormat, Cooking, CookingKind, Cut, Ingredient, ItemStack, ItemTable, Recipes,
    Shaped, Shapeless, Smithing,
};
use crate::storage::anvil::crafting::Transform;
use anyhow::Context as _;
use serde_json::Value;

use super::book::Groups;
use super::edits::Changes;
use super::{Tags, json};

/// The recipe types that are not built, with the milestone that builds each.
const LATER: [(&str, &str); 2] = [
    // A larger map needs the saved data of maps.
    ("minecraft:crafting_special_mapextending", "0.5.2"),
    ("minecraft:smithing_trim", "0.5.0"),
];

/// The folders of recipes that are not read, with the milestone that builds each.
const LATER_FOLDERS: [(&str, &str); 1] = [("brewing", "0.5.0")];

pub(super) struct Reader<'a> {
    pub(super) items: &'a ItemTable,
    pub(super) tags: &'a Tags,
    pub(super) format: &'a dyn ContainerFormat,
}

/// What a reader has read so far.
#[derive(Default)]
pub(super) struct Built {
    pub(super) recipes: Recipes,
    cuts: Vec<Cut>,
    book: Vec<crate::model::item::BookRecipe>,
    groups: Groups,
}

impl Built {
    fn finish(mut self) -> Recipes {
        self.recipes.cutting = self.cuts.into();
        self.recipes.book = Book::new(self.book);
        self.recipes
    }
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

    /// The result as the stack that a player gets, with the components that it names.
    pub(super) fn stack(&self, recipe: &Value) -> anyhow::Result<ItemStack> {
        let (id, count) = self.result(recipe)?;
        let kind = self.items.by_id(id).context("an unknown result")?;
        match recipe.get("result").and_then(|r| r.get("components")) {
            Some(components) => self.format.loot_stack(
                self.items,
                &kind.name,
                count.into(),
                &components.to_string(),
            ),
            None => ItemStack::new(kind, count),
        }
        .context("a result that is no stack")
    }

    pub(super) fn shaped(&self, recipe: &Value) -> anyhow::Result<Shaped> {
        let key = recipe.get("key").context("no key")?;
        let rows = recipe.get("pattern").and_then(Value::as_array);
        let rows: Vec<&str> = rows
            .context("no pattern")?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        // The empty rows and columns around the pattern are not part of it, as in vanilla.
        let empty = |r: &&str| r.chars().all(|c| c == ' ');
        let top = rows.iter().take_while(|r| empty(r)).count();
        let bottom = rows.len() - rows.iter().rev().take_while(|r| empty(r)).count();
        let rows = rows.get(top..bottom).context("an empty pattern")?;
        let used = |r: &&str| r.chars().position(|c| c != ' ');
        let left = rows.iter().filter_map(used).min().unwrap_or(0);
        let right = |r: &&str| r.chars().rev().position(|c| c != ' ').map(|p| r.len() - p);
        let width = rows.iter().filter_map(right).max().unwrap_or(0) - left;
        let pattern = rows
            .iter()
            .flat_map(|r| r.chars().skip(left).chain(std::iter::repeat(' ')).take(width))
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
            result: self.stack(recipe)?,
        })
    }

    pub(super) fn shapeless(&self, recipe: &Value) -> anyhow::Result<Shapeless> {
        let list = recipe.get("ingredients").and_then(Value::as_array);
        let ingredients = list.context("no ingredients")?.iter();
        Ok(Shapeless {
            ingredients: ingredients
                .map(|i| self.ingredient(i))
                .collect::<anyhow::Result<_>>()?,
            result: self.stack(recipe)?,
        })
    }

    fn cooking(
        &self,
        out: &mut Recipes,
        kind: CookingKind,
        id: &str,
        recipe: &Value,
    ) -> anyhow::Result<()> {
        let default = if kind == CookingKind::Smelting {
            200
        } else {
            100
        };
        let time = recipe.get("cookingtime").and_then(Value::as_u64);
        let cooking = Cooking {
            recipe: id.into(),
            result: self.stack(recipe)?,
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
            result: self.stack(recipe)?,
        })
    }

    fn smithing(&self, recipe: &Value) -> anyhow::Result<Smithing> {
        let part = |key: &str| {
            let value = recipe.get(key).with_context(|| format!("no {key}"))?;
            self.ingredient(value)
        };
        let inputs = [part("template")?, part("base")?, part("addition")?];
        let transform = Transform {
            inputs: inputs.clone(),
            result: self.stack(recipe)?,
        };
        Ok(Smithing {
            inputs,
            recipe: Arc::new(transform),
        })
    }

    /// Adds one recipe; `added` for a plugin's, which is tried before vanilla's.
    pub(super) fn add(
        &self,
        built: &mut Built,
        id: &str,
        recipe: &Value,
        added: bool,
    ) -> anyhow::Result<()> {
        let entry = self.book(&mut built.groups, id, recipe)?;
        built.book.extend(entry);
        let out = &mut built.recipes;
        let kind = recipe.get("type").and_then(Value::as_str);
        let cooking = match kind.context("a recipe has no type")? {
            "minecraft:crafting_shaped" => {
                let grids = if added {
                    &mut out.added.shaped
                } else {
                    &mut out.shaped
                };
                grids.push(self.shaped(recipe)?);
                return Ok(());
            }
            "minecraft:crafting_shapeless" => {
                let grids = if added {
                    &mut out.added.shapeless
                } else {
                    &mut out.shapeless
                };
                grids.push(self.shapeless(recipe)?);
                return Ok(());
            }
            "minecraft:stonecutting" => {
                built.cuts.push(self.cut(recipe)?);
                return Ok(());
            }
            "minecraft:smithing_transform" => {
                let smithing = self.smithing(recipe)?;
                let at = if added { 0 } else { out.smithing.len() };
                out.smithing.insert(at, smithing);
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
        self.cooking(out, cooking, id, recipe)
    }
}

/// Reads the recipes of the data with the `changes` of plugins.
pub(super) fn load(
    version: &Path,
    items: &ItemTable,
    tags: &Tags,
    format: &dyn ContainerFormat,
    changes: &Changes,
) -> anyhow::Result<Recipes> {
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
    let reader = Reader {
        items,
        tags,
        format,
    };
    let mut built = Built::default();
    for file in files {
        let name = file
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let id = format!("minecraft:{name}");
        if changes.removed.contains(&id) || changes.added.contains_key(&id) {
            continue;
        }
        let recipe = json(&file)?;
        let what = || file.display().to_string();
        reader
            .add(&mut built, &id, &recipe, false)
            .with_context(what)?;
    }
    for (id, recipe) in &changes.added {
        reader
            .add(&mut built, id, recipe, true)
            .with_context(|| id.clone())?;
    }
    Ok(built.finish())
}
