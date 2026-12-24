# i0524. Plugins read block and item facts from the host

Status: accepted

## Context

A plugin could turn a state name into an ID and back, no more, so plugins copied lists of logs and beds ([#524](https://github.com/orewyn/orewyn/issues/524)).

## Decision

A host contract `host:registry/read` with its own permission answers what `data/vanilla` says: tags of blocks and items, properties of a state (solid, hardness, light, right tool needed), properties of an item (stack size, durability, food), whether an item is the right tool for a state, and a state with one property changed. The SDK puts typed values on `Ctx` (`orewyn::registry`). Properties cross as `key=value` lines, as `host:clients` does, so a new key needs no new contract version. The data is read at the start when a plugin asks for the permission, else never.

The six questions of the [security standards](../design/security.md#before-you-merge-a-change): the input is names and IDs that a plugin already holds in its memory limit, and the host only looks them up; a call costs the calling plugin alone, under its time limit; nothing waits; unknown names, tags, states and values are errors, with tests; the contract is off until the manifest asks and the admin approves; nothing secret or about a player is read or logged.

## Consequences

The SDK does not ship the tables, so they cannot differ from the version that runs. A plugin that asks in a hot loop pays a host call each time; the answers never change, so it can keep them. Blast resistance is not in the data that `extract-data` writes and is not answered.
