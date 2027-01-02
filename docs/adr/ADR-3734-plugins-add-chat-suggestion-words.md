# ADR-3734. Plugins add words to the chat suggestions of a player

## Context

A plugin cannot make Tab suggest its emotes, channel names or mentions in chat. The client holds one list of custom words beside the player names, and `custom_chat_completions` adds to it, removes from it or replaces it.

## Decision

- `host:display/write` has `add-chat-words`, `remove-chat-words` and `set-chat-words` for one player. A new permission would guard nothing that this one does not.
- The host keeps the words of each plugin at each player. The client gets the union, always as a whole list, so it never needs to know which plugin added a word. A word that two plugins added stays while one of them keeps it.
- A word is 1 to 64 characters without spaces or control characters, and a plugin has at most 1024 words at a player. The host refuses a call over a limit with the reason, and the call changes nothing.
- The words of a plugin go when it stops, and those of a player when the player leaves. A client that moves to another instance drops them first.

## Consequences

Each change sends the whole list, at most once a tick and player. There is no call for everyone: a plugin adds its words when a player joins. `ponytail:` the words live in the kernel and not across a restart or an instance switch, as plugin links do ([ADR-0381](ADR-0381-plugins-set-server-links.md)).
