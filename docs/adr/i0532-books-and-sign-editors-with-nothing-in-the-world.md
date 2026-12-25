# i0532. Books and sign editors with nothing in the world

Status: accepted

## Context

Plugins need to show long styled text and to ask for a few short lines, as Bukkit's `openBook` and `openVirtualSign` do. A vanilla client only opens a book that it holds, and only opens the editor of a sign that it has.

## Decision

`host:dialogs/write` gets `open-book` and `open-sign-editor`; they are screens that a plugin shows, as dialogs are, and share the permission.

- A book: the client's held hotbar slot gets a written book with the pages, `open_book` opens it, and the slot gets its own item again, all in one send. The player never has the book. A plugin click on a page works as in a message ([ADR i0510](i0510-message-clicks.md)).
- A sign editor: the player gets a fake oak sign ([ADR i0518](i0518-plugins-show-fake-blocks.md)) four blocks below its feet, or above them at the bottom of the world, and the editor opens on it. The first `sign_update` for that position takes the sign away and raises `orewyn:player/sign-answer` for the plugin that opened it. Any other `sign_update` is a sign's, and is dropped unless a real sign's editor is open there. A player has one such editor; leaving or changing worlds ends it. Either screen closes what the player has open. An editor that replaces another takes the next of four places, because the client still sends the lines of the one it closes. The edge opens the editor after the chunk of its sign, so one asked for during a join still appears.

A sign at a position that the plugin names was the other choice. Every plugin would then have to find a free position within reach and put the block back.

## Consequences

Nothing in the world changes, so no protection rule or block event applies. A plugin that shows its own fake block at the same position sees it again when the editor closes. The answer to an editor whose plugin was turned off reaches nobody. A proxy older than link version 17 cannot show a book.
