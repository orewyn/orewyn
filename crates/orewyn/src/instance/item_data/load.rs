//! Reading the recipe files of the data, with the changes of plugins.

use std::sync::Arc;

use crate::model::item::{
    Book, BookRecipe, ContainerFormat, Cut, ItemTable, Recipes, StationFiles,
};
use crate::storage::anvil::crafting::BareGrind;
use anyhow::Context as _;
use orewyn_datapack::Content;
use serde_json::Value;

use super::Tags;
use super::book::Groups;
use super::edits::{Changes, Kind};
use super::recipes::Reader;

/// What a reader has read so far.
#[derive(Default)]
pub(super) struct Built {
    pub(super) recipes: Recipes,
    pub(super) cuts: Vec<Cut>,
    pub(super) book: Vec<BookRecipe>,
    pub(super) groups: Groups,
}

impl Built {
    fn finish(mut self) -> Recipes {
        self.recipes.cutting = self.cuts.into();
        self.recipes.book = Book::new(self.book);
        self.recipes
    }
}

/// Reads the recipes of the data and the packs with the `changes` of plugins. Without
/// `vanilla` there are no recipes of vanilla but those of the kinds that plugins turned on, a
/// grindstone that makes nothing.
pub(super) fn recipes(
    vanilla: bool,
    stations: &StationFiles,
    items: &ItemTable,
    content: &Content,
    format: &Arc<dyn ContainerFormat>,
    changes: &Changes,
) -> anyhow::Result<Recipes> {
    let tags = Tags {
        all: &content.tags,
        registry: "item",
    };
    let reader = Reader {
        items,
        tags: &tags,
        format: &**format,
    };
    let mut built = Built::default();
    // In the order of the IDs, so that two recipes of one pattern always give the same one.
    for (id, document) in &content.recipes {
        let shadowed = changes.removed.contains(id) || changes.added.contains_key(id);
        let given = vanilla || document.pack;
        if shadowed || !given && changes.kinds.is_empty() {
            continue;
        }
        let json = document.json().with_context(|| id.clone())?;
        if !given && !Kind::of(&json).is_some_and(|k| changes.kinds.contains(&k)) {
            continue;
        }
        // A recipe of a pack is read into nothing first, so that a broken one leaves no part.
        let checked = if document.pack {
            super::edits::check::bounds(&json)
                .and_then(|()| reader.add(&mut Built::default(), id, &json, false))
        } else {
            Ok(())
        };
        match checked {
            Ok(()) => reader
                .add(&mut built, id, &json, false)
                .with_context(|| id.clone())?,
            Err(why) => tracing::warn!(
                minecraft.recipe.id = %id,
                exception.message = %format_args!("{why:#}"),
                "a recipe of a data pack is left out"
            ),
        }
    }
    let inputs = tags.expand(&Value::from("#minecraft:brewing_potion_inputs"))?;
    let inputs = inputs.iter().filter_map(|n| Some(items.get(n)?.id));
    built.recipes.brewing.accept_inputs(inputs);
    for (id, recipe) in &changes.added {
        // It read when the plugin added it. A reload may have taken away a tag that it names.
        match reader.add(&mut Built::default(), id, recipe, true) {
            Ok(()) => reader
                .add(&mut built, id, recipe, true)
                .with_context(|| id.clone())?,
            Err(why) => tracing::warn!(
                minecraft.recipe.id = %id,
                exception.message = %format_args!("{why:#}"),
                "a recipe of a plugin is left out"
            ),
        }
    }
    built.recipes.format = Some(Arc::clone(format));
    super::stations::load(stations, items, &content.tags, &mut built.recipes)?;
    if !vanilla {
        built.recipes.grinding = Some(Arc::new(BareGrind));
    }
    Ok(built.finish())
}
