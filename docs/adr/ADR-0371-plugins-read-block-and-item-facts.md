# ADR-0371. Plugins read block and item facts from the host

## Context

A plugin that can only turn a state name into an ID and back has to copy lists such as logs and beds.

## Decision

- The host contract `host:registry/read`, with its own permission, answers what `data/vanilla` says: tags of blocks and items, properties of a state (solid, hardness, light, right tool needed), properties of an item (stack size, durability, food), whether an item is the right tool for a state, and a state with one property changed. The SDK puts typed values on `Ctx` (`orewyn::registry`).
- Properties cross as `key=value` lines, so a new key needs no new contract version.
- The data is read at the start when a plugin asks for the permission, else never.
- The host only looks up names and IDs; unknown names, tags, states and values are errors. The contract is off until the manifest asks and the admin approves. Nothing secret or about a player is read or logged.

## Consequences

The SDK does not ship the tables, so they cannot differ from the running version. A plugin that asks in a hot loop pays a host call each time and can keep the answers. Blast resistance is not answered.
