//! Reading the recipe files of the data, with the changes of plugins.

use std::path::Path;
use std::sync::Arc;

use crate::model::item::{Book, BookRecipe, ContainerFormat, Cut, ItemTable, Recipes};
use crate::storage::anvil::crafting::BareGrind;
use anyhow::Context as _;
use serde_json::Value;

use super::book::Groups;
use super::edits::{Changes, Kind};
use super::recipes::Reader;
use super::{Tags, json};

/// The folder of the recipes of the brewing stand, the one folder of recipes.
const BREWING: &str = "brewing";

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

/// Reads the recipes of the data with the `changes` of plugins. Without `vanilla` there
/// are the plugins' recipes and the vanilla ones of the kinds that they turned on only, a
/// grindstone that makes nothing and no loom.
pub(super) fn recipes(
    vanilla: bool,
    version: &Path,
    items: &ItemTable,
    tags: &Tags,
    format: &Arc<dyn ContainerFormat>,
    changes: &Changes,
) -> anyhow::Result<Recipes> {
    let dir = version.join("data/minecraft/recipe");
    let mut files = std::fs::read_dir(&dir)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", dir.display()))?
        .map(|e| Ok(e?.path()))
        .collect::<anyhow::Result<Vec<_>>>()?;
    for folder in files.iter().filter(|f| f.is_dir()) {
        anyhow::ensure!(
            folder.file_name().is_some_and(|n| n == BREWING),
            "{}: a folder of recipes that is not read",
            folder.display()
        );
    }
    files.retain(|f| f.extension().is_some_and(|e| e == "json"));
    // The order of the names, so that two recipes of one pattern always give the same one.
    files.sort();
    let reader = Reader {
        items,
        tags,
        format: &**format,
    };
    let mut built = Built::default();
    let brewing = dir.join(BREWING);
    let mut mixes = std::fs::read_dir(&brewing)
        .with_context(|| format!("reading {}", brewing.display()))?
        .map(|e| Ok(e?.path()))
        .collect::<anyhow::Result<Vec<_>>>()?;
    mixes.sort();
    let any = vanilla || !changes.kinds.is_empty();
    for file in files.into_iter().chain(mixes).filter(|_| any) {
        let name = file
            .strip_prefix(&dir)
            .unwrap_or(&file)
            .with_extension("")
            .to_string_lossy()
            .into_owned();
        let id = format!("minecraft:{name}");
        if changes.removed.contains(&id) || changes.added.contains_key(&id) {
            continue;
        }
        let recipe = json(&file)?;
        if !vanilla && !Kind::of(&recipe).is_some_and(|k| changes.kinds.contains(&k)) {
            continue;
        }
        let what = || file.display().to_string();
        reader
            .add(&mut built, &id, &recipe, false)
            .with_context(what)?;
    }
    let inputs = tags.expand(&Value::from("#minecraft:brewing_potion_inputs"))?;
    let inputs = inputs.iter().filter_map(|n| Some(items.get(n)?.id));
    built.recipes.brewing.accept_inputs(inputs);
    for (id, recipe) in &changes.added {
        reader
            .add(&mut built, id, recipe, true)
            .with_context(|| id.clone())?;
    }
    built.recipes.format = Some(Arc::clone(format));
    if vanilla {
        super::stations::load(version, items, tags, &mut built.recipes)?;
    } else {
        built.recipes.grinding = Some(Arc::new(BareGrind));
    }
    Ok(built.finish())
}
