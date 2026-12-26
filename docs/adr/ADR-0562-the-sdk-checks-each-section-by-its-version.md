# ADR-0562. The SDK checks each section by its version

## Context

A block plugin holds copies of the sections it reads ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)). A list of changed sections at the start of each call would make the host check every copy, also those the call never reads.

## Decision

- A call carries no list. The SDK asks for a section with the version of its copy the first time a call reads it. The host compares the section with what it gave out under that version, and answers `none` while they are the same. A plugin's own write is applied to both, so it does not make its copy stale.
- A set answers the stale sections: what the core changes as a set reacts makes the sections of those blocks stale in the running call.
- Block behaviour is the interface `orewyn:block/behaviour`, with one function for each kind of call, such as `random-ticks`. A new hook adds a function to the interface and a hook to `[plugin.blocks]`, and the host looks each function up by name, so a built plugin keeps working.
- Claims are by block in the manifest, `[plugin.blocks]`, with the permission `host:blocks/behaviour`, so that conflicts are known before anything starts.
- The claimed ticks of a world run after its other ticks, block events included.

## Consequences

- A block event that a set queues from a random tick runs in the next tick.
- A set raises no block event such as `orewyn:block/grow`.
