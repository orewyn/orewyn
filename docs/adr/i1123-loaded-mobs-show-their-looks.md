# i1123. Loaded mobs show their looks

Status: accepted. It lifts a limit of [ADR i1036](i1036-entities-are-saved-with-their-chunk.md).

## Context

The entities of a vanilla world kept their NBT, but a client saw every mob in its default look ([issue 1123](https://github.com/orewyn/orewyn/issues/1123)). The keys of an NPC's look ([ADR i0543](i0543-npcs-of-any-entity-kind.md)) already turn a colour or a variant into entity data.

## Decision

- The table of those keys moves from the plugin host to `orewyn::model::appearance`, so both use one set of indices and names.
- `vanilla:anvil` reads vanilla's keys (`AppearanceFormat`), since the kernel reads no NBT. The kernel asks when it takes an entity up, and what it saved itself wins.
- The NBT stays as it was and is written back.
- A baby takes its looks from one parent, but not what is the parent's own: its name, and a shorn coat.

Rejected: storing the values when the chunk is read. `SavedEntity` is shared with plugins and knows no entity data.

## Consequences

- What a mob wears or holds, its sound variant, its owner and the weather of a copper golem are not shown. A changed size does not change its box.
- A name keeps its colours and styles, not its click and hover events or the arguments of a translation.
- A baby born in orewyn has no vanilla keys of its own, so vanilla shows it in the default look.

The security questions ([standards](../design/security.md)): the input is the entity NBT of a world that the instance loads, already decoded within the limits of the region files. A number or name that vanilla does not know is left out. There is no new listener, packet, host import, queue or config key.
