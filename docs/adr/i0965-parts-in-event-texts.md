# i0965. The texts of events carry their parts

Status: accepted

## Context

[i0509](i0509-rich-text-parts.md) gave a `Text` clicks, hovers and other parts, but the `span` record of `orewyn:status` held words, a colour and style bits only. Every event with a text uses that record, so a MOTD, a chat format and a kick reason lost their parts. WIT records cannot nest, and a hover holds a text.

## Decision

`orewyn:status` 0.4.0 adds `extra: option<list<u8>>` to `span`: the block of tagged parts of i0509, in the same bytes. The host refuses a decision with a part that the client cannot read and logs why. The kernel refuses a hover of an item that the data does not have, because only it holds the item data. A length limit on an event text now counts what the parts carry, such as a hover text. The server list and the login refusal render the same component as play does.

## Consequences

A plugin built against 0.3.0 is built again. A plugin that writes the `span` record itself adds `extra: None`. A reaction reads the parts that a decision set.
