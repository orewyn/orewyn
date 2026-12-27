# ADR-0733. An `nbt` part of a book reads command storage

## Context

[ADR-0712](ADR-0712-an-nbt-part-of-a-book-reads-the-saved-form.md) let a command storage read as empty, as there was none. [ADR-0727](ADR-0727-plugins-read-and-change-data-as-nbt.md) added command storage.

## Decision

An `nbt` part with `storage` reads the command storage of that ID as `host:nbt` holds it at that tick, or as it was saved where nothing has loaded it yet. As in vanilla, it needs no operator level, and a storage that nothing was put in is an empty compound.

## Consequences

A book reads each namespace from disk at most once, and on the tick thread, as a `host:nbt` call does.
