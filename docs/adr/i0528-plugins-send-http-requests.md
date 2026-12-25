# i0528. Plugins send HTTP requests through the instance

Status: accepted

## Context

A plugin has no sockets, so it cannot call a webhook, a web shop or a ban list. A plugin that can name any address could also reach services inside the admin's network.

## Decision

- A host import `host:http/send` (permission `host:http/send`) takes a method, URL, headers and body. It returns a ticket, and the answer arrives in a later tick as a message, as a profile lookup does. The instance sends the request with `reqwest`; the plugin never holds a socket.
- The permission alone reaches nothing, because `plugins.approve-all-permissions` is on by default. The admin lists hosts for each plugin: `permissions.hosts` for public addresses, `permissions.private-hosts` for a private network or this machine. An entry is `host` (the port of the scheme) or `host:port`.
- The name is resolved once, every address is checked, and the connection goes to those addresses, so a name cannot change between the check and the use. The proxy settings of the environment are not used.
- Each redirect is checked as the first URL is. At most 5 are followed, none from `https` to `http`, and on a change of origin only `content-type` is kept.
- Limits: 8 requests open for each plugin, 1 MiB of request body and of answer body, 10 s for a request and its redirects.
- A request that is not sent is answered too, with the reason. So the answer, and not the config, is what the recording holds (input `fetched`), and a replay sends nothing. A reason never holds the URL.

## Consequences

- An answer takes at least until the next tick.
- A recording holds the status, headers and body of each answer; `set-cookie` is dropped before the plugin sees it. A secret in an answer body stays in the recording.
- A change to the hosts needs a restart.
- No streaming, WebSocket or cookie jar, and no HTTP proxy. An instance behind one cannot send.
- The manifest's `permissions.network` stays `false`: plugins still open no sockets.
