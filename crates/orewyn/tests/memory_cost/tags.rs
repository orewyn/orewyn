//! What the resolved tags and what their readers make from them keep
//! ([ADR-2689](../../../../docs/adr/ADR-2689-readers-share-the-resolved-tags.md)).

use std::path::Path;

use orewyn::vanilla::progress::catalogue::Source;
use stats_alloc::Region;

use super::{ALLOC, kept};

/// The bytes of the resolved tags, and those that the readers of the tags add to them: the
/// advancements, which keep the tags of six registries, and the registries that block
/// behaviour, the features, loot and commands keep.
pub(crate) fn kept_for_tags(version: &Path) -> anyhow::Result<[usize; 2]> {
    let mut content = orewyn_datapack::Content::vanilla(version)?;
    let registries: Vec<String> = content.tags.registries().map(str::to_owned).collect();
    anyhow::ensure!(registries.len() > 10, "the tags are missing");
    let tags = &content.tags;
    let (readers, made) = kept(|| {
        let shared: Vec<_> = registries.iter().map(|r| tags.registry(r)).collect();
        (Source::new(tags), shared)
    });
    drop(made);
    // What dropping them gives back is what they kept.
    let held = std::mem::take(&mut content.tags);
    let region = Region::new(ALLOC);
    drop(held);
    Ok([region.change().bytes_deallocated, readers])
}
