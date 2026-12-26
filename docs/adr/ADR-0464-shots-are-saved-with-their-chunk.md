# ADR-0464. Shots are saved with their chunk

## Context

Arrows, tridents and thrown things must survive a stop, and vanilla's in a loaded world must fly on.

## Decision

- A shot is an entity of the store, saved with its chunk ([ADR-0448](ADR-0448-entities-are-saved-with-their-chunk.md)). It is written with vanilla's fields: `Owner`, `LeftOwner`, `HasBeenShot`, `Item` of a thrown thing, and of an arrow or trident `item`, `inGround`, `life`, `shake`, `pickup`, `damage`, `crit`, `PierceLevel`, `DealtDamage`, `Fire` and `SoundEvent`. What vanilla reads off `weapon` (Punch, Channeling and Loyalty) is kept in the `orewyn` compound.
- A projectile that another program wrote is run, with what its `weapon` and trident give. A summoned one that stands still says so by having no `shot` in the `orewyn` compound, and stays still.
- The thrower is kept by UUID and found again when here. Until then anyone may pick up a trident, as in vanilla, and a Loyalty trident waits.
- The fields are untrusted input: numbers must be finite and stacks are read by the item table.

## Consequences

- Firework rockets, fishing bobbers, area effect clouds and lightning do not come back after a load.
- No `weapon` and no `inBlockState` are written, so vanilla gives an arrow of orewyn no Punch.
- `pickup` 0 of vanilla is read as creative only, and written back as that.
- The entities that a piercing arrow has flown through are forgotten.
