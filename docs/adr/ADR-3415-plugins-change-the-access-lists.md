# ADR-3415. Plugins read and change the access lists with permissions of their own

## Context

Only `/version` stays a command of Orewyn ([ADR-3413](https://github.com/orewyn/orewyn/pull/3423)), so a plugin provides `op`, `ban` and `whitelist` and needs to reach the lists.

## Decision

- `host:access/read` reads the four lists and `host:access/write` changes them. Each is its own permission.
- A change is a call of the management protocol, queued for the end of the tick, so files, disconnects, the cluster and notifications behave as for a management client. Each is logged with the plugin.
- A change names a player by UUID and name. A plugin finds the UUID on the lists or, in offline mode, from the name (`find`), else with `host:profiles` ([ADR-0375](ADR-0375-plugins-look-up-profiles.md)).

## Consequences

- A plugin with the write permission can make anyone an operator.
- A change answers nothing. A plugin reads the list first to say that nothing changed.
- A banned player reads vanilla's ban message, not the reason that the built-in command adds. The reason shows at their next login.
