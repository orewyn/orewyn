# ADR-0357. A click in a message can raise a plugin event

## Context

A button in chat should not need a command that every player can type. Vanilla has a `custom` click action.

## Decision

- A text takes a plugin click: an `id`, `data` (at most 256 bytes), a number of uses and a time (at most a day). It crosses the contract as a part of the text's wire form, so it needs no host call or permission of its own.
- The host stamps the sending plugin into the clicks of a `host:display/write.message`. A click in any other text has no plugin and the edge sends it without a click. Only a message keeps a plugin click; the host takes it out of every other text.
- The edge keeps the offer with the connection and sends only a number, as an `orewyn:message` custom click. `id`, `data` and the uses never leave the instance, so a client cannot forge them.
- A click raises `orewyn:player/message-click` with the plugin's ID. It is react only, and every subscriber sees it.
- The number is random, so that a button left in chat from before a switch of instance presses nothing.
- A connection holds at most 256 offers; the oldest goes first. A move to another instance ends them.
- A click packet is under the frame limit and the packet budget, costs one map lookup, and only a number that this connection was sent does anything. Bad input is dropped. Only a plugin with `host:display/write` can offer a click.

## Consequences

A click in a title, dialog, item or plugin-rewritten chat line does nothing.
