# i1702. A plugin whose behaviour a world uses is never stopped

Status: accepted

Replaces what [0039](0039-trap-counting-across-copies.md) says about plugins that a world uses.

## Context

`traps-before-disable` turned off any plugin, the world generator too, and then no more chunks were made. The owner decided: "Essential behaviour plugins like world gen can't be killed without stopping world gen or other things", and that no kind of plugin says which they are: "their criticality is defined by the behaviours they register/define".

## Decision

A plugin is critical while a loaded world uses a behaviour that it provides. No manifest and no config says it.

| Behaviour | In use when |
|---|---|
| An engine contract that a world takes from a plugin (today the generator) | a loaded world has the plugin as its provider |
| A claim on blocks or stations | a world is loaded |

A plugin that a critical one requires is critical too. One function, `orewyn::plugin::critical`, gives the answer. The kernel calls it when a world loads or unloads, after a reload and after it turns a plugin off.

- Traps, memory failures, missed deadlines and copies that do not start end one copy. A new copy that does not start is tried again after 1 second, then twice as long each time, up to 1 minute.
- A chunk step that failed is tried again at once, then with the same waits, for as long as something wants the chunk. The third failure in a row raises an alert. A pregeneration goes on past such a chunk and names it.
- `traps-before-disable` traps within 10 minutes raise an alert and nothing else.
- While the instance runs, a changed toggle or a removed package of a critical plugin applies at the next start. A reload of new code still works.
- A start stops when a plugin that a world of the config needs does not load, or lacks an approval.

A plugin that is not critical keeps the rule of 0039.

## Consequences

A broken generator leaves holes where it fails and costs one try a minute for each such chunk that is wanted; it no longer stops the world. An admin who wants it off turns it off in the config and restarts. A package with a block claim that fails to link now stops the start.

Physics and light come from the instance today. When a plugin can provide them or the minds of mobs, its contract is added to what `work_out_critical` collects.
