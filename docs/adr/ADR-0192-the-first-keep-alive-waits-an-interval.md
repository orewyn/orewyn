# ADR-0192. The first keep-alive of play waits one interval

## Context

A vanilla client that gets a keep-alive while it is still switching to play has no outbound protocol to answer with, and disconnects.

## Decision

The first keep-alive is sent one `keep-alive-interval-ms` after the client enters play, as vanilla does. A ping needs no such delay.

## Consequences

The latency of a player is unknown until then. A client that sends nothing is checked for silence from the first keep-alive on, which the config keeps below the timeout.
