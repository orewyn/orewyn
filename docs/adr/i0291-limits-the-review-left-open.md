# i0291. The limits that the review of 22 December left open

Status: accepted

## Context

The review of 2026-12-22 ([ADR 0152](0152-security-standards-and-their-guard-rails.md)) left four findings for later: a share of the action queue for each player, a size and rate limit for plugin log lines, a size budget for network NBT and the permissions of the plugin cache directory. The NBT budget was built since: a value from the network may take 2 MiB of decoded memory, as vanilla counts it. The other three were open.

## Decision

- **Action queue.** At most 1,024 actions of one player wait in the queue, a sixteenth of an instance's queue. Over it, the newest action of that player is dropped and logged at `debug`. The player stays: the packet budget already disconnects a client that sends too fast, and a kernel that lags must not turn into disconnects. A full queue is logged at most once in 10 seconds.
- **Plugin log lines.** A message is cut at 4 KiB; the attributes of a line have their own limits ([ADR i1462](i1462-plugins-record-telemetry-through-the-host.md)). A plugin writes at most 1,000 lines of each level in 10 seconds; the rest are left out, and one warning in that time says so. Each level has its own count, so a flood of debug lines takes no warning with it, also when the debug lines are filtered out.
- **Plugin cache directory.** On Unix the instance makes it with mode 0700. If it is there already and its group or everyone can write to it, the instance does not use it and says how to fix it. It does not change the mode, because the path may be one that others use. Wasmtime writes into the subdirectory `compiled`, which the instance sets to mode 0700 at each start, so the umask of a run does not matter. The check reads mode bits only, not the owner or an ACL of the cache directory.

No config keys: nothing suggests that an admin needs other numbers.

## Consequences

A flood of one player or one plugin costs that one only. A plugin that logs more than 100 lines of a level each second loses lines. An instance whose cache directory was made with a umask of 002 compiles its plugins at every start until the admin runs `chmod go-w` on it. Each cache is compiled once more, into `compiled`; the old files can be deleted.
