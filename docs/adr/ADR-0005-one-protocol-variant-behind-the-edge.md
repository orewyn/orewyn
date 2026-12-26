# ADR-0005. Only the protocol and the edge know Java packets

## Context

orewyn supports the latest Java Edition release first. Other Java versions and Bedrock must not need a rewrite.

## Decision

Only `orewyn::protocol` and `orewyn::edge` know Java packet types. The edge turns packets into neutral types (player profile, disconnect reason), and other modules use only neutral types and bytes. The test client is the one exception: it speaks the Java protocol from the client side.

## Consequences

A new variant adds a schema version range or a new edge, and leaves the other modules alone.
