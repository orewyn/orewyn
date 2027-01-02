# ADR-3740. Orewyn's own management methods are `orewyn:`, in the same table

## Context

The management protocol served vanilla's methods only ([ADR-0253](ADR-0253-the-management-protocol.md)). A panel must see which plugins run, which vanilla has no method for.

## Decision

- **Names.** A method or notification of Orewyn's own is in the namespace `orewyn:`. It is never an alias of a name without a namespace, which is `minecraft:`.
- **One table.** It is a row of the same table as vanilla's, so `rpc.discover` lists it. Its components are named `orewyn:` too. The comparison with vanilla's schema leaves both out and nothing else.
- **Plugins.** `orewyn:plugins` lists each plugin with its ID, version, state (`on`, `off`, `paused`), reason and the permissions that wait for approval. `orewyn:notification/plugins/changed` carries the plugins that changed, or why a reload was refused.
- **Source.** The host says which plugins are on at the start and after each reload, and the kernel which are paused, both into the store of the access lists, which tells the listeners. A read needs no tick and is not recorded for a replay.

## Consequences

A client that knows only vanilla ignores the new names. A reason is text of a plugin or an error: secrets and addresses are redacted, and a config file that does not parse is named without its quoted line. A plugin that did not load at the start stays `off` until its package leaves or joins.
