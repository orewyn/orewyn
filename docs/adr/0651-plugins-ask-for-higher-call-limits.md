# 0651. A plugin asks for higher call limits, and the admin allows them

Status: accepted

## Context

Every plugin call has a hard deadline (20 ms) and every copy a memory limit (64 MiB), from `[plugin-limits]`. Some plugins need more for some work. The only way was to raise the limit of every plugin, and the deadline could not pass 25 ms ([ADR 0027](0027-plugin-config-tables.md)). The owner asked that a plugin can override the limits if required, and that it does not by default.

## Decision

- A manifest can ask in `[plugin.limits]` for `hard-deadline-ms` (1 to 1000) and `memory-mib` (1 to 4096).
- The request applies only when the config sets `raise-limits = true` in the plugin's `[plugins."<id>"]` table. The default is `false`. It is not a permission, so `approve-all-permissions`, which is on by default, does not allow it.
- A plugin that is not allowed still starts, with the instance's limits, and the log says what it asked for.
- A request never lowers a limit. The soft deadline stays, so long calls still show as overruns.
- The bound of half a tick stays for the instance-wide key. It does not bound an allowed plugin.
- A change of `raise-limits` in a running instance reloads that plugin.

## Consequences

- One heavy plugin gets more without weakening the limits of the others.
- A call still holds the tick. An allowed plugin can make a tick late for every player, up to one second for each call. That is the admin's choice for each plugin. Running long calls beside the tick is the upgrade path if it becomes a problem.
- A limit belongs to the copy that runs. A caller with the default deadline that calls a raised provider directly still traps at its own deadline.
- While any plugin has `raise-limits`, the edge waits up to one second longer for the kernel to answer a status request.
- The test harness allows the request of every plugin, so tests run with the limits that the plugin asks for.
