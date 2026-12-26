# ADR-0356. Plugin text carries clicks, hovers and the other parts in the wire form

## Context

Plugins need clicks, hovers, translations, key bindings, insertions, fonts and shadow colours in texts that cross the contracts as bytes.

## Decision

The style bit 128 of a span says that a block of tagged parts follows its words. Texts inside a part (a hover, a translation argument) use the same form, at most 8 deep. The SDK and the model keep the parts in a boxed `Extra`, so a plain span stays small. The `span` record of `orewyn:status` carries them as `extra`.

The host refuses a part that the client cannot read: an address that is not `http` or `https`, a command with control characters or `§`, a name that is not a `namespace:path`, an item that the data does not have. A client that meets one disconnects.

## Consequences

A new part is a new tag.
