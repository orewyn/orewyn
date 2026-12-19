# 0006. One protocol variant, behind the edge boundary

Status: accepted

## Context

v1 supports only the latest Java Edition release. Other Java versions and Bedrock come later and must not need a rewrite.

## Decision

Only `loam-protocol` and `loam-edge` know Java packet types. The edge turns packets into neutral types (player profile, disconnect reason). Other crates use only neutral types and bytes. The test client is the one exception: it exists to speak the Java protocol from the client side.

## Consequences

A new variant adds a schema version range or a new edge, not changes in `loam-net`, `loam-auth`, `loam-config` or `loam-server` internals.
