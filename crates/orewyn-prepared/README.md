<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-prepared

Purpose: the container of the prepared data file, which keeps tables made from other files so that a later start does not parse those again ([ADR-2971](../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)). It knows no table: `orewyn` lists the sections.

Public API:

- `write`: the file with its sections, written atomically, also when several instances write at once.
- `read`, `parse`: opens a file, or any source that can seek, and reads its header, which the given `Identity` must have made (version of the game, extraction, hash of the code). `Refused` says why any other file is not used.
- `Prepared::section`: reads the bytes of one section alone, checked against its SHA-256. `Prepared::names`: the sections.

The file is read as untrusted input: it is at most 128 MiB, has at most 64 sections, and a damaged one never panics.

Must not depend on any crate of the workspace but `orewyn-storage`.
