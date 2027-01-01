<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-datapack

Purpose: the data packs of a world, found, ordered and filtered as vanilla does ([ADR-0708](../../docs/adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)). Every reader of pack files goes through it.

Public API:

- `Packs::open`: the packs of a `datapacks` folder, ordered by the `Lists` of `level.dat`.
- `Packs::find`: the file of the highest pack that has it. `Packs::hides`: whether a `filter` hides the vanilla file too.
- `Packs::list`, `Packs::copies` and `Packs::read_copy`: every file by its path, for a reader that wants the file of each pack. A link that leaves its pack is not followed.
- `Packs::dialog`: a dialog of the packs with the dialogs of the packs that a click in it shows; `Packs::has_dialog` says whether a pack gives one.
- `Packs::each`: every file that a reader wants, lowest pack first, within one limit on all bytes.
- `Packs::warn_unread`: one warning for each pack that holds kinds that nothing reads.
- `read_file`: one bounded file beside the packs.
- `Content::load`: the tags and recipes of the vanilla data with those of the packs on top, and what the packs change of the loot files (`Loot`). `VanillaFiles`: the vanilla tag and recipe files as compact JSON text, which a caller may keep so that a later start opens none of them; `Content::load_with` takes them. `Tags`: every registry's tags, nested ones resolved, which every reader of tags shares.

The files are untrusted input: each file, all files that `each` reads, the files of one pack, `pack.mcmeta` and its patterns are bounded.

Must not depend on any crate of the workspace.
