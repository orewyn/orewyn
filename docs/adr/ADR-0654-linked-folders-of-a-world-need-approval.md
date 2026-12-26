# ADR-0654. Linked folders of a world need the admin's approval

## Context

A world archive from elsewhere can hold a link to a folder, and a save then creates or replaces files with fixed names outside the world (CWE-59). [ADR-0529](ADR-0529-no-write-through-a-link-in-a-world.md) followed linked folders, because an admin may link `region/` to another disk on purpose.

## Decision

This replaces the last sentence of the decision of ADR-0529. Before an instance or a tool first writes a world folder, it refuses the world if a link in it leads to a folder that is neither inside the world nor inside a folder of `worlds.allowed-links`, which is empty by default. Allowed folders are searched too.

## Consequences

- An admin who linked a folder of a world elsewhere must add the target to `worlds.allowed-links` before the next start.
- A read-only world is not checked: nothing is written to it.
- A link to a file, or to nothing, is not checked: ADR-0529 already keeps writes out of it.
- The check runs once, when the world is opened. It does not stop a link that another process plants while the instance runs.
- Each open lists every folder of the world.
