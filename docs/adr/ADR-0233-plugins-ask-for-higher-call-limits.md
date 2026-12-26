# ADR-0233. A plugin asks for higher call limits, and the admin allows them

## Context

Every plugin call has a hard deadline (20 ms) and every copy a memory limit (64 MiB) from `[plugin-limits]` ([ADR-0025](ADR-0025-plugin-config-tables.md)). Some plugins need more, without raising the limit of every plugin.

## Decision

- A manifest can ask in `[plugin.limits]` for `hard-deadline-ms` (1 to 1000) and `memory-mib` (1 to 4096).
- The request applies only when the config sets `raise-limits = true` in the plugin's `[plugins."<id>"]` table. The default is `false`. It is not a permission, so `approve-all-permissions` does not allow it.
- A plugin that is not allowed still starts, with the instance's limits, and the log says what it asked for.
- A request never lowers a limit. The soft deadline stays, so long calls still show as overruns.
- The bound of half a tick stays for the instance-wide key. It does not bound an allowed plugin.
- A change of `raise-limits` in a running instance reloads that plugin.

## Consequences

- An allowed plugin can make a tick late for every player, up to one second for each call.
- A limit belongs to the copy that runs. A caller with the default deadline that calls a raised provider directly still traps at its own deadline.
- While any plugin has `raise-limits`, the edge waits up to one second longer for the kernel to answer a status request.
- The test harness allows the request of every plugin.
