# i0429. Warn operators of failing saves and a full disk

Status: accepted

## Context

A failed save was only a log line that repeats, and a stop ended as if all was well. Vanilla 26.4.1 looks at the usable space of the world's disk after each save and each failed chunk load or save. Below 64 MiB it logs a warning, and the dedicated server sends `low_disk_space_warning` to the players of operator level 3 or higher.

## Decision

- A storage says how much can still be written for a world (`usable_space`); the Anvil, Linear, Slime and Polar storages ask the file system. The kernel looks every 100 ticks and warns below 64 MiB, as vanilla.
- A failed save of chunks, player data, a time or a world border sends the same warning, **also with space left**: the disk, its permissions or the storage are broken either way, and the client has no other packet for it. Vanilla does not do this.
- Operators of level 3 or higher are warned, at most once a minute, and again while the trouble goes on. With none online the warning waits.
- `orewyn_save_failures_total` counts failures and `orewyn_disk_usable_bytes` shows the fullest disk.
- A world border that was not written is written again later.
- After the last save of a stop, the kernel logs what storage does not have, and the binary exits with status 1.

## Consequences

An operator may see "low disk space" when the cause is another one; the log names it. A service manager that restarts on a failed exit also restarts after a stop that lost data. A storage that is a plugin cannot report its free space, because the contract has no call for it.
