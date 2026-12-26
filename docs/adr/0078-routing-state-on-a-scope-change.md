# 0078. State entries are routed by key when a scope changes

Status: superseded by [i1585](i1585-the-state-of-a-plugin-is-one-piece.md)

## Context

An admin can change a plugin from instance to world scope, or to region scope, and back. The copies change: one copy becomes one per world, or the reverse. The saved entries must find the right copies.

## Decision

- Same scope: each new copy receives the entries of its own key.
- Scope change: each entry goes to the copy that owns its key. An instance copy owns all keys. A world copy owns the keys `world(w)` of its world and the sections in it. A region copy owns the sections in its region. Each entry reaches exactly one copy; an entry for a world or region that has no copy is dropped with a log line.
- An `instance` entry cannot go to a world or region copy. A scope change that would drop one is refused as part of the reload set check, with the plugin and the reason. Collecting saves from the old copies happens at the tick boundary, so the refusal for this case is made there: the set rolls back.
- Routing is a pure function of the entries and the new copies' keys, so a property test can check that each entry reaches exactly one copy.

## Consequences

State survives a scope change in either direction as long as the plugin keyed it. A plugin that keys everything as `instance` cannot be moved to world scope while it holds state; the admin must restart it without state (disable, reload, enable).
