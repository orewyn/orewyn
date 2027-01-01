# ADR-2689. Readers share the resolved tags

## Context

The tags are resolved once ([ADR-0725](ADR-0725-the-tags-of-packs-are-resolved-once.md)), but block behaviour, the features, loot, advancements, commands and spawning each made a copy of their own: 6.8 MB of copies of 1.3 MB of tags.

## Decision

`orewyn-datapack` holds the resolved tags in the form that every reader uses, and a reader keeps a pointer to the tags of a registry (`RegistryTags`), never a copy of them. A member's name is held once for all tags. A tag keeps its members in the order of the files, which a draw depends on, and their places ordered by name, which a lookup searches.

## Consequences

- A lookup is two binary searches and allocates nothing.
- A reader that needs the members ordered by name takes `Tag::sorted`.
- A reader that keeps its own copy brings the cost back. `crates/orewyn/tests/memory_cost.rs` holds the tags and what is made from them to a budget.
