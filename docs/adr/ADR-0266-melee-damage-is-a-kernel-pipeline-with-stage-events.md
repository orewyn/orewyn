# ADR-0266. Melee damage is a kernel step, with attack and damage events

## Context

A native extension cannot reach health or velocity from an apply hook, and event fields have no float type.

## Decision

- The kernel applies melee (`orewyn::kernel::melee`), as it applies block changes. A plugin changes it through events, and replaces it by cancelling them. There is no `vanilla:combat` extension.
- `orewyn:player/attack` is a client action with a `cancel` field. `orewyn:player/damage` is raised by the kernel for each hit, with `cancel` and one value field for each input of the damage stages. A watched damage event is applied one tick later; a hit that nobody watches is applied at once.
- The stage fields are whole thousandths, and `resistance` is a level. The SDK shows them as `f32`.
- The client names its target by the entity ID that it was shown, and only something it was shown can be hit. The eye must be within 6 blocks of the target's box, 8 in creative mode: vanilla's range of 3 and its margin.
- The stages are prepared again when a waiting hit lands, so invulnerability from a hit in between counts. A decision replaces a stage only if it changed it.
- Every damage source calls the same `strike`, so it passes the same event and stages.
