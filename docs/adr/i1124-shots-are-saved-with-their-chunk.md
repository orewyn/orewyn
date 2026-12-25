# i1124. Shots are saved with their chunk

Status: accepted. It adds what [ADR i1036](i1036-entities-are-saved-with-their-chunk.md) and [ADR i0642](i0642-projectiles-fly-in-the-kernel.md) left out.

## Context

Arrows, tridents and thrown things were lost at a stop, and vanilla's in a loaded world stood still ([issue 1124](https://github.com/orewyn/orewyn/issues/1124)).

## Decision

- A shot is an entity of the store, saved with its chunk as the others are. It is written with vanilla's fields: `Owner`, `LeftOwner`, `HasBeenShot`, `Item` of a thrown thing, and of an arrow or trident `item`, `inGround`, `life`, `shake`, `pickup`, `damage`, `crit`, `PierceLevel`, `DealtDamage`, `Fire` and `SoundEvent`. What vanilla reads off `weapon` (Punch, Channeling and Loyalty) is kept in the `orewyn` compound.
- A projectile that another program wrote is run, with what its `weapon` and its trident give. A `summon`ed one that stands still says so by having no `shot` in the `orewyn` compound, and stays still.
- The thrower is kept by UUID and found again when it is here. Until then anyone may pick up its trident, as in vanilla, and a Loyalty trident waits.

## Consequences

Known limits, each a shortcut:

- Firework rockets, fishing bobbers, area effect clouds and lightning are not saved.
- No `weapon` and no `inBlockState` are written, so vanilla gives an arrow of orewyn no Punch.
- `pickup` 0 of vanilla is read as creative only, and written back as that.
- The entities that a piercing arrow has flown through are forgotten.

The security questions ([standards](../design/security.md)): the new input is more fields of the entity file of a world that the instance loads, read by the same decoder within the same limits, with numbers that must be finite and stacks read by the item table. There is no new listener, packet, host import, queue or config key.
