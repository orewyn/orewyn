//! Reading the recipe files of the data, with the changes of plugins.

use std::path::Path;

use crate::model::item::{Book, BookRecipe, ContainerFormat, Cut, ItemTable, Recipes};
use anyhow::Context as _;

use super::book::Groups;
use super::edits::Changes;
use super::recipes::Reader;
use super::{Tags, json};

/// The folders of recipes that are not read, with the milestone that builds each.
const LATER_FOLDERS: [(&str, &str); 1] = [("brewing", "0.5.0")];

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

/// Reads the recipes of the data with the `changes` of plugins.
pub(super) fn recipes(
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
