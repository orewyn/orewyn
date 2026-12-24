# i0509. Plugin text carries clicks, hovers and the other parts in the wire form

Status: accepted

## Context

A `Span` of the SDK held words, a colour and five style bits, and `host:display`, `host:menus` and `host:dialogs` carry texts as bytes. Plugins need clicks, hovers, translations, key bindings, insertions, fonts and shadow colours.

## Decision

The sixth style bit that was free, 128, says that a block of tagged parts follows a span's words. Texts inside a part (a hover, a translation argument) use the same form, at most 8 deep. The SDK and the model keep the parts in a boxed `Extra`, so a plain span stays small. The host refuses a part that the client cannot read: an address that is not `http` or `https`, a command with control characters or `§`, a name that is not a `namespace:path`, an item that the data does not have. A client that meets one leaves the server.

The `span` record of `orewyn:status` does not change. Changing it changes a versioned contract that every event with a text uses, which is a change of its own.

## Consequences

Old bytes read as before. A plugin that writes a `Span` with all its fields must add `extra`. A new part is a new tag. Events' texts carry no parts until the `orewyn:status` record does.
