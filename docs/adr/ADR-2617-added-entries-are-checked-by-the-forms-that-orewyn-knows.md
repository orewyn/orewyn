# ADR-2617. Added registry entries are checked by the forms that Orewyn knows

## Context

[ADR-2615](ADR-2615-plugins-add-registry-entries-as-data.md) asks for a check as strict as the client's. Vanilla's codecs of enchantment effects, predicates and particles have far more forms than its own entries use, and a form that is checked wrong disconnects every client.

## Decision

- `orewyn-registry` holds a form for each registry: the keys, variants, value types and ranges that it knows. Anything else is refused, although the client might ignore or read it. A new form is added with a test when a pack or plugin needs it. Every entry of vanilla's passes.
- Of a biome, only what the client reads is checked and sent: the climate, the effects and the synced attributes.
- Until a game instance can send its entries to a proxy ([#2619](https://github.com/orewyn/orewyn/issues/2619)), it leaves them out with a warning, because the proxy numbers the registries without them.

## Consequences

Some entries that a vanilla server takes are refused, with the key or variant in the log. A new game version needs the forms read against its codecs.
