# 0650. Plugins serve HTTP through the instance

Status: accepted

## Context

A plugin must answer HTTP, first to serve MCP. A plugin has no sockets and runs only when the kernel calls it.

## Decision

- The instance owns the listener. A plugin gets the host contract `host:http/serve`, with a permission of the same name, and never a socket. A request for `/<namespace>/<name>/...` reaches the plugin `namespace:name`.
- A request arrives like a database reply: a message from `host:http` in the copy's inbox, recorded as a kernel input, so a replay needs no network. The plugin answers with `respond(number, response)`, in that call or a later one. The plugin entry point does not change.
- The listener needs `http.enabled = true` (default `false`) and binds to `127.0.0.1`. The permission alone opens nothing, because `plugins.approve-all-permissions` is on by default.
- HTTP/1.1 with `hyper`, already in the lock file through `reqwest`, with `hyper-util` and `http-body-util`.
- Limits: 64 connections, 32 open requests for each plugin, 16 KiB of headers, a 1 MiB request body, an 8 MiB response body, 10 s for the headers and for the body, 30 s for the response.
- On a loopback address the `Host` header must name this machine, against DNS rebinding. Authentication and the `Origin` check are the plugin's.
- Only the instance-scope copy serves.

## Consequences

- A response takes at least until the next tick.
- A plugin is called only when something arrives for it, so a late response needs an event, a message or a reply to wake the plugin.
- No TLS, streaming, keep-alive or WebSocket. A reverse proxy gives TLS.
- A recording holds the requests, with `authorization`, `cookie` and `proxy-authorization` redacted. A plugin that checks them can answer differently in a replay.
