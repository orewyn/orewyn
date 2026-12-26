# i0196. Melee damage is a kernel step, with attack and damage events

Status: accepted

## Context

The combat rules of [ADR 0220](0220-pure-combat-rules.md) had no caller. The [combat milestone](../milestones/combat.md) asks for vanilla hits between players, with the damage stages as event fields, and for combat as a `vanilla:combat` extension "where the event pipeline allows". No native behaviour extension exists, an apply hook cannot reach health or velocity, and event fields have no float type.

## Decision

- The kernel applies melee (`orewyn::kernel::melee`), as it applies block changes. A plugin changes it through events, and replaces it by cancelling them. There is no `vanilla:combat` extension.
- `orewyn:player/attack` is a client action with a `cancel` field. `orewyn:player/damage` is raised by the kernel for each hit, with `cancel` and one value field for each input of the stages. A watched damage event is applied one tick later, as block and portal events are; a hit that nobody watches is applied at once.
- The stage fields are whole thousandths, and `resistance` is a level. The SDK shows them as `f32`. A float field type would widen the sidecar format, the WIT and the merge code for one event.
- The client names its target by the entity ID that it was shown, and only a shown player can be hit. The eye must be within 6 blocks of the target's box, 8 in creative mode: vanilla's range of 3 and its margin.
- The stages are prepared again when a waiting hit lands, so invulnerability from a hit in between counts. A decision then replaces a stage only if it changed it.

## Consequences

- Every later damage source calls the same `strike`, so it passes the same event and stages.
- Until [#200](https://github.com/orewyn/orewyn/issues/200) adds death, a player who would die is healed in full.
- Health is not saved, item enchantments are not read and shields do not wear yet ([#578](https://github.com/orewyn/orewyn/issues/578)).
- Effects are not read yet either, so `protection`, `resistance` and `absorption` start at 0 and only plugins set them.
- Climbing and riding do not yet prevent a critical hit.
