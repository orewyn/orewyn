<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-registry

Purpose: the entries that data packs, and later plugins, add to the registries that clients get ([ADR-2615](../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)). An entry that the client could not read must never reach it, because the client then disconnects.

Public API:

- `REGISTRIES`: the registries that can be added to.
- `load`: checks the entries, leaves out those that fail, keeps the limits and gives the NBT that clients are sent.
- `Known`: what an entry may name. The caller says what the vanilla data and the packs have.

The entries are untrusted input. Each form lists the keys that it reads, and an entry with any other key is refused. So a form that vanilla's own entries do not use can be refused although the client would read it. Add it to the form, with a test, when a pack needs it.

It does not read files: a pack and a plugin give the same JSON.
