# ADR-0089. `host:clients` acts on players, and a setback drops stale moves

## Context

A plugin that polices players must kick them, move them back and change their game mode. A setback is useless if moves that the client sent before it saw the teleport can undo it.

## Decision

- The host package `host:clients` has two interfaces: `read`, which decide may call, and `manage`. Each needs the permission of the same name (`host:clients/read`, `host:clients/manage`).
- Changes are queued like every other host request and applied after the plugin calls of a tick, in the order asked. The kernel keeps each player's game mode and abilities, so reads are deterministic and replay.
- A kick ends the play state with a disconnect packet that carries the reason.
- The setback rule: a teleport sends the position packet with a new teleport ID, and the edge drops every move packet until the client confirms that ID. The kernel's position of the player is the target from the tick that applies the teleport.

## Consequences

Every plugin in one package must ask for every permission that the package's component imports.
