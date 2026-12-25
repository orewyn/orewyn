# i0510. Clicks in messages

Status: accepted

## Context

A plugin that offers a button in chat had to register a command that every player can type. Adventure and Paper have click callbacks. Vanilla has a `custom` click action whose packet dialogs already use.

## Decision

- A text takes a plugin click: an `id`, `data` (at most 256 bytes), a number of uses and a time (at most a day). It crosses the contract as a part of the text's wire form, so no new host call or permission is needed.
- The host stamps the sending plugin into the clicks of a `host:display/write.message`. A click in any other text has no plugin and the edge sends it without a click.
- The edge keeps the offer with the connection and sends only a number, as `orewyn:message` custom click. `id`, `data` and the uses never leave the instance, so a client cannot forge them.
- A click raises `orewyn:player/message-click` with the plugin's ID, as `dialog-answer` does. It is react only, and every subscriber sees it.
- The number is random, so that a button left in chat from before a switch of instance presses nothing.
- Only a message keeps a plugin click; the host takes it out of every other text. The link is version 6, and a proxy before it gets no message with a click.
- A connection holds at most 256 offers; the oldest goes first. A move to another instance ends them.

## The six questions of the security standards

- Largest input: a custom click packet, under the frame limit; a click's data is 256 bytes, checked when the plugin sends it.
- What it costs: one map lookup for each click.
- Who can send it: any client, under the packet budget; only a number that this connection was sent does anything.
- What it can reach: the event, which every plugin that subscribes to it hears.
- Bad input: dropped.
- Default: only a plugin with `host:display/write` can offer a click.

## Consequences

- A click in a title, dialog, item or plugin-rewritten chat line does nothing. Offering more places means calling the offer where they are sent.
- A plugin built before this must be built again, because the client events gained a case.
