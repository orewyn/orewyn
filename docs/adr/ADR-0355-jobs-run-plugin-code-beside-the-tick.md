# ADR-0355. Jobs run plugin code beside the tick

## Context

A plugin call holds the tick and has a short deadline, raising the limit ([ADR-0233](ADR-0233-plugins-ask-for-higher-call-limits.md)) makes the tick late, and a plugin has no threads of its own.

## Decision

- `host:jobs/run`, with a permission of the same name: `start(input)` returns a ticket. Two threads of the instance run the jobs.
- A job is a fresh instance of the calling plugin's component, so it shares no memory with the live one. `init` runs and `start` does not.
- Its linker defines the log and nothing else: every other import traps. A job sees no live world and changes nothing.
- It is called through the `tick` of the entry point: one message from `host:jobs/run` holds the input, and the job answers with a `host:jobs/done` command. The WIT world has no export for it, so a plugin without jobs does not change.
- It has its own memory limit, as large as that of the plugin, and its own deadline, `plugin-limits.job-deadline-ms` (default 10 s, at most 60 s).
- The result arrives as a message from `host:jobs`, as a picture does ([ADR-0234](ADR-0234-plugins-render-pictures-beside-the-tick.md)). The recording keeps the result and its tick, so a replay runs no job.
- Input and result are at most 1 MiB, checked before the input is copied and before the result is kept, and an error text is cut to 4 KiB. A plugin has at most 4 jobs open, and 64 wait in the instance. A trap or a bad answer is an error for the caller. A failed job logs the plugin ID and the reason, not the input.

Rejected: an exported `job` function, which every plugin in every language would have to export; running on the live instance, which could not tick meanwhile; slicing the work over ticks in the plugin, which still takes it from the tick.

## Consequences

Plugins that fill both threads delay the jobs of others by at most the deadline for each job ahead, never a tick. `ponytail:` two threads for the instance and one deadline for every plugin; the upgrade path is a config key for the threads and a `[plugin.limits]` request for the deadline. `ponytail:` each job builds its linker anew; the upgrade path is an `InstancePre` for each plugin. A job cannot call the contracts of other plugins or host contracts such as `host:registry/read`. What a job logs is not logged again by a replay.
