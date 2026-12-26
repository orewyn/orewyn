# 0165. One module for Velocity modern forwarding

Status: accepted

## Context

orewyn accepts players from a Velocity proxy, and the orewyn proxy of the proxy and clusters milestones will send players to Paper the same way. The payload layout is not in the Velocity documentation. Velocity is GPL-3.0 and orewyn is MIT.

## Decision

- `orewyn::edge::forwarding` holds both the writer and the reader of the payload, so sending and accepting cannot differ. The code is our own, written from a description of the layout.
- The payload is read with the generated types of `orewyn-protocol` (`GameProfile` has the same fields), with their limits. No codec is written by hand for it.
- The reader checks the HMAC-SHA256 signature, in constant time, before it looks at any field.
- The request asks for version 4 (lazy session), which has the fields of version 1. The reader takes 1 and 4. Versions 2 and 3 carry a chat key that only clients before 1.19.3 have, and are refused.

## Consequences

The future proxy and the tests use the same writer as the reader expects. The tests cannot find a mistake that the writer and the reader share: only a run against Velocity or Paper can. The writer was run against Paper ([ADR i0272](i0272-forwarding-to-external-instances.md)); the reader against Velocity is still to be done. A new forwarding version of Velocity needs a change here.
