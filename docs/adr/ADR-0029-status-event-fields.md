# ADR-0029. Limit what a status decision can set

## Context

The edge owns what reaches the client.

## Decision

A decision on the server list ping sets any of these fields; the manifest declares which.

| Field | Type | Limit |
|---|---|---|
| `motd` | text spans (text, colour, style flags) | 2048 characters in total; a longer MOTD is ignored |
| `version-name` | string | none beyond the JSON limit |
| `protocol` | int | none |
| `online`, `max` | non-negative int | none |
| `sample` | entries of name and UUID | 24 entries and 96 characters for each name; the rest is cut |
| `favicon` | PNG bytes | exactly 64 x 64, at most 12 KiB |

- A field that no plugin declares keeps the edge's default. A decision for a field that the plugin did not declare is dropped with a log line.
- Plugins see the client's protocol number, the host name and port from the handshake, the remote address, the online count and the defaults.
- The edge builds the JSON and the favicon data URL. A decision never carries JSON.

## Consequences

The limits keep the status response under the protocol's string limit. The WIT records are the plugin ABI.
