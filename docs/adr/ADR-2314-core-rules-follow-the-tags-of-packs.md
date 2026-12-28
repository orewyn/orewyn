# ADR-2314. Core rules that vanilla decides by a tag follow the tags of the packs

## Context

A data pack changes a tag to change a rule, such as what can be climbed or which mobs are undead. Rules of the core that name blocks or entity types in code do not see that change ([ADR-0725](ADR-0725-the-tags-of-packs-are-resolved-once.md)).

## Decision

Climbing, what stops a fall, the immunities of mobs to effects, the traits of mobs in a fight and the tags of points of interest read the merged tags of [ADR-0725](ADR-0725-the-tags-of-packs-are-resolved-once.md). A mob that its provider calls undead takes Smite also when its type is not in `#sensitive_to_smite`.

## Consequences

- The blocks of each point of interest type stay in code, as in vanilla.
- Without vanilla's data a rule of this list has no members, apart from climbing in the physics, which then names vanilla's blocks.
- The path and spawn reports of the extraction are still computed with vanilla's tags.
