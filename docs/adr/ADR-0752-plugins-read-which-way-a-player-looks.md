# ADR-0752. Plugins read which way a player looks

## Context

A plugin that sets a respawn point gives a yaw that it cannot read, so the point looks south ([#2143](https://github.com/orewyn/orewyn/issues/2143)). Only a command's sender and some events carry a rotation.

## Decision

- `host:clients/read` gets `rotation`, the yaw and pitch of a player as of the start of the tick, beside `stance`. It may be called in decide.
- The yaw is what the client says. It is not kept within one turn.

## Consequences

- A plugin that keeps the yaw asks for `host:clients/read` too.
- A plugin that turns a player with `teleport` reads the new value in the next tick.
