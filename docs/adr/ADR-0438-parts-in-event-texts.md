# ADR-0438. The texts of events carry their parts

## Context

Every event with a text uses the `span` record of `orewyn:status`. WIT records cannot nest, and a hover holds a text.

## Decision

- The `span` record of `orewyn:status` 0.4.0 has `extra: option<list<u8>>`: the block of tagged parts of [ADR-0356](ADR-0356-rich-text-parts.md), in the same bytes.
- The host refuses a decision with a part that the client cannot read and logs why. The kernel refuses a hover of an item that the data does not have, because only it holds the item data.
- A length limit on an event text counts what the parts carry, such as a hover text.
- The server list and the login refusal render the same component as play does.
