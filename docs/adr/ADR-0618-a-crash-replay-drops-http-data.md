# ADR-0618. The replay of a crash report drops the data of HTTP requests

## Context

Admins share crash reports, and the replay in one held the path, query, body and most headers of each HTTP request. The instance cannot know by name which of them is a secret.

## Decision

The replay of a crash report keeps of a request the method, the `/<namespace>/<name>` prefix of the path, and the values of `accept`, `content-length`, `content-type`, `host` and `user-agent`, without protected secrets and addresses. Everything else becomes `<redacted>`. The recording at `replay.path` is unchanged: it stays on the machine, readable by its owner alone.

## Consequences

A replay of a crash report differs where a plugin used what was removed, so a crash that an HTTP request caused may not happen again from it. The admin's own recording still holds the request.
