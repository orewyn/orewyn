# ADR-3751. Changed config keys apply while the instance runs

## Context

An admin had to restart to change the server list or the log level, although the management protocol changes most of those in play ([ADR-0317](ADR-0317-change-settings-and-rules-while-running.md)) and the config file is already watched for the plugins ([ADR-0061](ADR-0061-the-reload-trigger-and-reload-sets.md)).

## Decision

- **What applies.** The settings of ADR-0317 that have a config key, the `difficulty` of a world, `log.level` and the `log-level` of a plugin. Every other key is read at start, and the log names each one that changed. A key that decides who may connect at all, such as `online-mode`, is never applied in play; the whitelist keys are, as a command changes them too.
- **One switch.** `plugin-reload.enabled = false` also turns this off: one key says whether an edit of the file does anything to a running instance. The same `poll-ms` and `debounce-ms` apply.
- **Only a change applies.** The instance compares the file with the file it read last, never with the values it runs. A value that a command, the protocol or a plugin set stays until its key changes in the file.
- **All or nothing.** A file that does not parse or holds a wrong value changes nothing.
- **Same path as the protocol.** The settings go to the kernel as management calls, so a replay sees them. On a game instance, the settings that ADR-0317 leaves to the proxy are not applied.
- **Names only.** The log names keys and never a value.

## Consequences

A proxy and a service instance read their whole file at start. Removing a `difficulty` key leaves the world's saved difficulty. A changed `log.level` has no effect while `RUST_LOG` is set.
