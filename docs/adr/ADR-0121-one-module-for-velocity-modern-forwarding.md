# ADR-0121. One module for Velocity modern forwarding

## Context

orewyn accepts players from a Velocity proxy and sends players to Paper the same way. Velocity is GPL-3.0 and orewyn is MIT.

## Decision

- `orewyn::edge::forwarding` holds both the writer and the reader of the payload, so sending and accepting cannot differ. The code is our own, written from a description of the layout.
- The payload is read with the generated `GameProfile` type and its limits. No codec is written by hand for it.
- The reader checks the HMAC-SHA256 signature, in constant time, before it looks at any field.
- The request asks for version 4 (lazy session). The reader takes versions 1 and 4. Versions 2 and 3 carry a chat key that only clients before 1.19.3 have, and are refused.

## Consequences

Tests cannot find a mistake that the writer and the reader share. A new forwarding version of Velocity needs a change here.
