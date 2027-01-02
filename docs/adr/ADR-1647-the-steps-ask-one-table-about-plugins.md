# ADR-1647. The steps ask one table about plugins

## Context

A copy of a plugin cannot go to another thread with a world. The steps of the simulation read the copies to ask whether a plugin hears an event or runs, which version a component has and which spawn rules exist, and they compared the claims of blocks in every tick. All of these change only at a start or a reload.

## Decision

- The table of [ADR-0573](ADR-0573-one-table-says-which-plugin-hears-an-event.md) also holds the version of each component and the spawn rules. It is shared by reference and nothing writes to it after it is built.
- The claims of blocks and items are taken, and the table of each world made again, when that table is built. Not in the block step.
- A step of the simulation reads the plugins only to call one for a claimed block.
- A paused plugin stays in both tables ([ADR-0663](ADR-0663-a-plugin-that-keeps-trapping-is-paused.md)): its spawn rules stop only when the admin turns it off.

## Consequences

A new question of a step about plugins gets its answer in the table. Something that changes the answer between two reloads must build the table again.
