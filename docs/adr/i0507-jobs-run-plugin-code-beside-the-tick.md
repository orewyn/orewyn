# i0507. Jobs run plugin code beside the tick

Status: accepted

## Context

A plugin call holds the tick and traps after 20 ms. A plugin that plans a maze, searches a large graph or builds a schematic needs longer, and raising the limit ([ADR 0651](0651-plugins-ask-for-higher-call-limits.md)) makes the tick late. A plugin has no threads of its own.

## Decision

- `host:jobs/run@0.1.0`, permission `host:jobs/run`: `start(input)` returns a ticket. Two threads of the instance run the jobs.
- A job is a fresh instance of the calling plugin's component, so it shares no memory with a live copy. `init` runs and `start` does not.
- Its linker defines the log and nothing else: every other import traps. A job sees no live world and changes nothing.
- It is called through the `tick` of the entry point: one message from `host:jobs/run` holds the input, and the job answers with a `host:jobs/done` command. The WIT world gets no new export, so a plugin without jobs does not change.
- It has its own memory limit, as large as that of a copy, and its own deadline, `plugin-limits.job-deadline-ms`.
- The result arrives as a message from `host:jobs`, as a picture does ([ADR 0660](0660-plugins-render-pictures-beside-the-tick.md)). The recording keeps the result and its tick, so a replay runs no job.

## Alternatives

- An exported `job` function in the world: every world plugin, in every language, would have to export it.
- Running the job on the plugin's live copy: the copy could not tick while the job runs.
- Slicing the work over ticks in the plugin: possible today, but each author writes the state machine, and the work still comes out of the tick.

## Security

The [six questions](../design/security.md#before-you-merge-a-change):

1. Input and result are at most 1 MiB, checked before the input is copied to a job and before the result is kept, and an error text is cut to 4 KiB. The guest's memory limit bounds what it can build before that.
2. A plugin pays: 4 jobs open for each, 64 waiting in the instance. Two plugins that fill both threads delay the jobs of others by at most the deadline for each job ahead, never a tick.
3. The deadline ends a job that never ends.
4. A trap or a bad answer is an error for the caller. The host reads the answer with the reader of rendered pictures, which takes any bytes.
5. A plugin asks for the permission and the admin approves it. The deadline default is 10 s and the config refuses more than 60 s.
6. A failed job logs the plugin ID and the reason, not the input.

## Consequences

`ponytail:` two threads for the instance and one deadline for every plugin; upgrade path: a config key for the threads and a `[plugin.limits]` request for the deadline. Each job builds its linker and instance anew, about the cost of a new copy; upgrade path: keep an `InstancePre` for each plugin. A job cannot call the contracts of other plugins or the pure host contracts such as `host:registry/read`; upgrade path: link those that only read what never changes. What a job logs is not logged again by a replay.
