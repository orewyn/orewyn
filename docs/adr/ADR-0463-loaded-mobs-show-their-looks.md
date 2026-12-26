# ADR-0463. Loaded mobs show their looks

## Context

The entities of a vanilla world keep their NBT, but a client would see every mob in its default look.

## Decision

- The table of the keys of an NPC's look ([ADR-0382](ADR-0382-npcs-of-any-entity-kind.md)) is in `orewyn::model::appearance`, so loaded mobs and NPCs use one set of indices and names.
- `vanilla:anvil` reads vanilla's keys (`AppearanceFormat`), since the kernel reads no NBT. The kernel asks when it takes an entity up, and what it saved itself wins. The values are not read with the chunk, because `SavedEntity` is shared with plugins and knows no entity data.
- The NBT stays as it was and is written back.
- A baby takes its looks from one parent, but not the parent's name or shorn coat.
- A number or name that vanilla does not know is left out.

## Consequences

- A mob's sound variant, its owner and the weather of a copper golem are not shown. A changed size does not change its box.
- A name keeps its colours and styles, not its click and hover events or the arguments of a translation.
- A baby born in orewyn has no vanilla keys, so vanilla shows it in the default look.
