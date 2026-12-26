# i1533. The SDK checks each section by its version

Status: accepted

## Context

[ADR i1532](i1532-plugins-give-blocks-their-behaviour.md) lets a plugin hold copies of the sections it reads, and starts each call with the list of sections that others changed since the last one. To make that list the host has to check every copy that the plugin holds, in every call, also the ones that the call never reads. A call of the architecture review asked for a version on each section read instead.

## Decision

- **The call carries no list.** The SDK asks for a section with the version of its copy the first time a call reads it. The host compares the section with what it gave out under that version, and answers `none` while they are the same. A plugin's own write is applied to both, so it does not make its copy stale.
- **A set answers the stale sections.** What the core changes as a set reacts makes the sections of those blocks stale in the running call.
- **The level is one call.** `orewyn:block/behaviour` has one function for each kind of call; `random-ticks` is the first. Later hooks add functions to the interface and hooks to `[plugin.blocks]`, and the host looks each function up by name, so a built plugin keeps working.
- **Claims are by block in the manifest**, `[plugin.blocks]`, with the permission `host:blocks/behaviour`, so that conflicts are known before anything starts.
- **The claimed ticks of a world run after its other ticks**, block events included.

## Consequences

- The cost of staying current is one comparison for each section that a call reads, and nothing for the others.
- A block event that a set queues from a random tick runs in the next tick, not the same one.
- A set raises no block event such as `orewyn:block/grow`.
