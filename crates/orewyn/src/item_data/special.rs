//! The recipes that read components, from the data into what storage crafts.

use std::ops::RangeInclusive;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_model::item::{Ingredient, ItemKind, SpecialRecipe};
use orewyn_storage::anvil::crafting::{Shapes, Special};
use serde_json::Value;

use super::recipes::Reader;

/// The shapes that an item can give a firework star.
const SHAPES: [&str; 4] = ["large_ball", "star", "creeper", "burst"];

impl Reader<'_> {
    fn part(&self, recipe: &Value, key: &str) -> anyhow::Result<Ingredient> {
        let value = recipe.get(key).with_context(|| format!("no {key}"))?;
        self.ingredient(value)
    }

    fn made(&self, recipe: &Value) -> anyhow::Result<(Arc<ItemKind>, u8)> {
        let (id, count) = self.result(recipe)?;
        let kind = self.items.by_id(id).context("an unknown result")?;
        Ok((Arc::clone(kind), count))
    }

    fn transmute(&self, recipe: &Value) -> anyhow::Result<Special> {
        // An empty result is the input's own item.
        let named = recipe.get("result").is_some_and(|r| r.get("id").is_some());
        let (result, count) = if named {
            let (kind, count) = self.made(recipe)?;
            (Some(kind), count)
        } else {
            (None, 1)
        };
        Ok(Special::Transmute {
            input: self.part(recipe, "input")?,
            material: self.part(recipe, "material")?,
            materials: range(recipe.get("material_count"), 1..=1, 8)?,
            result,
            count,
            add_materials: recipe
                .get("add_material_count_to_result")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    }

    fn star(&self, recipe: &Value) -> anyhow::Result<Special> {
        let given = recipe.get("shapes").context("no shapes")?;
        let shapes = SHAPES
            .into_iter()
            .filter(|s| given.get(s).is_some())
            .map(|s| Ok((s, self.part(given, s)?)))
            .collect::<anyhow::Result<Shapes>>()?;
        Ok(Special::Star {
            shapes,
            trail: self.part(recipe, "trail")?,
            twinkle: self.part(recipe, "twinkle")?,
            fuel: self.part(recipe, "fuel")?,
            dye: self.part(recipe, "dye")?,
            result: self.made(recipe)?.0,
        })
    }

    /// A recipe of a type that reads components.
    pub(super) fn special(
        &self,
        kind: &str,
        recipe: &Value,
    ) -> anyhow::Result<Arc<dyn SpecialRecipe>> {
        let part = |key: &str| self.part(recipe, key);
        let made = || self.made(recipe);
        let special = match kind {
            "minecraft:crafting_transmute" => self.transmute(recipe)?,
            "minecraft:crafting_special_firework_star" => self.star(recipe)?,
            "minecraft:crafting_special_repairitem" => Special::Repair,
            "minecraft:crafting_dye" => Special::Dye {
                target: part("target")?,
                dye: part("dye")?,
                result: made()?.0,
            },
            "minecraft:crafting_imbue" => Special::Imbue {
                source: part("source")?,
                material: part("material")?,
                result: made()?.0,
                count: made()?.1,
            },
            "minecraft:crafting_special_bannerduplicate" => Special::BannerCopy {
                banner: part("banner")?,
                result: made()?.0,
            },
            "minecraft:crafting_special_bookcloning" => Special::BookCopy {
                source: part("source")?,
                material: part("material")?,
                generations: generations(recipe)?,
                result: made()?.0,
            },
            "minecraft:crafting_special_shielddecoration" => Special::Shield {
                banner: part("banner")?,
                target: part("target")?,
                result: made()?.0,
            },
            "minecraft:crafting_decorated_pot" => Special::Pot {
                sides: [part("back")?, part("left")?, part("right")?, part("front")?],
                result: made()?.0,
            },
            "minecraft:crafting_special_firework_rocket" => Special::Rocket {
                shell: part("shell")?,
                fuel: part("fuel")?,
                star: part("star")?,
                result: made()?.0,
                count: made()?.1,
            },
            "minecraft:crafting_special_firework_star_fade" => Special::Fade {
                target: part("target")?,
                dye: part("dye")?,
                result: made()?.0,
            },
            other => anyhow::bail!("an unknown recipe type {other}"),
        };
        Ok(Arc::new(special))
    }
}

/// Vanilla's integer bounds: a number, or an object with `min` and `max`.
fn range(
    value: Option<&Value>,
    default: RangeInclusive<u8>,
    most: u8,
) -> anyhow::Result<RangeInclusive<u8>> {
    let Some(value) = value else {
        return Ok(default);
    };
    let number = |v: &Value| -> anyhow::Result<u8> {
        Ok(u8::try_from(v.as_u64().context("a bound is no number")?)?)
    };
    if value.is_number() {
        let n = number(value)?;
        return Ok(n..=n);
    }
    let min = value.get("min").map_or(Ok(1), number)?;
    let max = value.get("max").map_or(Ok(most), number)?;
    Ok(min..=max)
}

fn generations(recipe: &Value) -> anyhow::Result<RangeInclusive<i32>> {
    let range = range(recipe.get("allowed_generations"), 0..=1, 2)?;
    Ok(i32::from(*range.start())..=i32::from(*range.end()))
}
