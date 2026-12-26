# ADR-0592. A plugin whose behaviour a world uses is never stopped

## Context

Turning off a world generator after too many traps stops world generation. How essential a plugin is follows from the behaviours that it registers, not from a kind that it declares.

## Decision

A plugin is critical while a loaded world uses a behaviour that it provides. No manifest and no config says it.

| Behaviour | In use when |
|---|---|
| An engine contract that a world takes from a plugin (generator, mobs) | a loaded world has the plugin as its provider |
| A claim on blocks or stations | a world is loaded |

A plugin that a critical one requires is critical too. `orewyn::plugin::critical` gives the answer, and the kernel asks when a world loads or unloads, after a reload and after it turns a plugin off. A new engine contract is added to what `work_out_critical` collects.

- Traps, memory failures, missed deadlines and copies that do not start end one copy. A new copy that does not start is tried again after 1 second, then twice as long each time, up to 1 minute.
- A failed chunk step is tried again at once, then with the same waits, for as long as something wants the chunk. The third failure in a row raises an alert. A pregeneration goes on past such a chunk and names it.
- `traps-before-disable` traps within 10 minutes raise an alert and nothing else.
- While the instance runs, a changed toggle or a removed package of a critical plugin applies at the next start. A reload of new code works.
- A start stops when a plugin that a world of the config needs does not load or lacks an approval.

A plugin that is not critical is turned off, with its hard dependents, when its copies have trapped `traps-before-disable` times in all.

## Consequences

A broken generator leaves holes where it fails and costs one try a minute for each such chunk that is wanted. An admin who wants it off turns it off in the config and restarts. A package with a block claim that fails to link stops the start.
