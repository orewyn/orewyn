# 0114. Client information and latency through the kernel's input

Status: accepted

## Context

A plugin reads what the client said about itself (brand, `minecraft:register` channels, settings), the connection's latency and whether the player flies ([player control milestone](../milestones/player-control.md)). The edge sees these; plugins run on the kernel. A read that went straight to the edge's state would differ between a run and its replay ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)).

## Decision

- The edge collects the brand, the registered channels (at most 128, [bounded in length](i1831-registered-channels-are-bounded.md)) and the client settings in configuration, and sends them with the join in `ConnectionInfo.client`.
- In play, the edge tells the kernel each change on the presence channel as `EdgeEvent::Client`: the round trip of each answered keep-alive, settings sent again, and the flying flag of the client's abilities packet. The kernel records each as `Input::Client`, so a replay feeds them back.
- The kernel keeps them in the player's client row; `host:clients/read` adds `client-info` (`key=value` lines) and `latency` (milliseconds, -1 before the first answer).
- `ponytail:` custom payloads in play other than client settings are not passed on. Upgrade path: the custom payload event of the movement milestone.

## Consequences

Plugins read client facts deterministically, one tick late. A keep-alive interval of a few seconds makes the latency coarse; the ping and pong transaction primitive of the movement milestone gives finer timing.
