# 0063. Approve plugin permissions by default

Status: superseded by [i0293](i0293-approve-plugin-permissions-one-by-one.md)

## Context

A plugin stays off until the config approves every permission its manifest requests. For local testing this meant a long `permissions.approved` list for each plugin before anything ran. The design says the admin approves each permission at install.

## Decision

- `plugins.approve-all-permissions` is a boolean, `true` by default, also in the generated config file.
- When true, every requested permission counts as approved, and the server logs one warning at start that names the key.
- When false, behaviour is as before: only `permissions.approved` counts. The per-plugin lists work with either value.
- `ponytail:` one switch for all plugins; upgrade to a per-plugin or per-source trust setting when a plugin repository exists.

## Consequences

A fresh server runs any plugin in its plugin folder with all permissions it asks for. An admin of a server with untrusted plugins sets the key to false. Plugins are still sandboxed: the permissions bound what imports link.
