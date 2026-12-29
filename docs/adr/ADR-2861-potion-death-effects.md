# ADR-2861. Potion death effects run in the kernel, and a mob saves its fire, air and fall

## Context

Wind charged, weaving, oozing and infested are effects that Orewyn gives and counts down, but they did nothing to the world. A mob also lost its fire, air and fall distance over a save.

## Decision

- The kernel does what vanilla 26.4.1 does for the four effects, as it does for the other status effects. Wind charged, weaving and oozing act when the body goes: 20 ticks after a death, or at the respawn of a player who is sooner. Infested acts at each hit that counts, with a chance of one in ten.
- A dead player's effects are held until then, because they end at the death.
- Fire, air and fall distance are written into the NBT that an entity keeps, as `Fire`, `Air` and `fall_distance`, so every world format holds them without a new field.

## Consequences

- No particles show, as for a wind charge.
- A player who leaves between the death and the respawn leaves no cobwebs, slimes or gust.
- A diver's air is saved on its own scale. A mob such as an axolotl, whose vanilla air the running world does not count, keeps the stored `Air` while it breathes and is saved on the scale of a player once it holds its breath.
