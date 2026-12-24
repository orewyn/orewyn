# i0432. Server links and the code of conduct

Status: accepted

## Context

Vanilla shows the admin's links in the pause menu and can ask every player to accept a code of conduct before play ([issue 432](https://github.com/orewyn/orewyn/issues/432)). Reading a text takes longer than a client should get for the rest of the way to play.

## Decision

- Both are set in `[join]`, off by default. The links are a map of label to `http` or `https` URL; the labels that the client translates are written as keys, any other label is shown as written. The text is one `<language>.txt` for each language in a folder, picked and stripped of formatting codes as vanilla does, and read once at start.
- Both are sent in the configuration state, the text after the registries. No plugin takes part (a plugin can change the links in play, [ADR i0539](i0539-plugins-set-server-links.md)).
- The wait for acceptance has its own limit, `join.code-of-conduct-timeout-ms` (5 minutes), and does not count against `pre-play-timeout-ms`. Keep-alives and the packet budget of play apply meanwhile. Bans and the whitelist are checked again after it.

## Consequences

- Vanilla's `bug-report-link` is `join.server-links.bug-report`; vanilla has no timeout for the code of conduct.
- A player who is reading holds a place of `max-players` for up to the timeout, not `pre-play-timeout-ms`. An instance with the code of conduct on can be filled for longer by clients that only answer keep-alives, within the limits on connections and logins for each address.
- A change to the files needs a restart.
