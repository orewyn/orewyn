# 0286. The first keep-alive of play waits one interval

Status: accepted

## Context

The play state sent its first keep-alive as soon as it began. A vanilla 26.4.1 client sometimes disconnected about a second after login with `Pipeline has no outbound protocol configured, can't process ServerboundKeepAlivePacket`.

The client switches to play in three steps: it sets up the inbound protocol, sends `finish_configuration`, then sets up the outbound protocol. It handles a keep-alive on the network thread, so one that arrives before the last step is answered while there is no outbound protocol.

## Decision

The first keep-alive is sent one `keep-alive-interval-ms` after the client enters play, as vanilla does. A ping needs no such delay: the client handles it on its main thread, after the switch.

## Consequences

The latency of a player is unknown for the first 15 seconds, as in vanilla. A client that sends nothing is checked for silence from the first keep-alive on, which the config keeps below the timeout.
