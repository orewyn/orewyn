# ADR-0332. Warn operators of failing saves and a full disk

## Context

A failed save that only repeats in the log goes unnoticed. Vanilla warns operators when the world's disk is nearly full.

## Decision

- A storage says how much can still be written for a world (`usable_space`). The kernel looks every 100 ticks and warns below 64 MiB, as vanilla.
- A failed save of chunks, player data, a time or a world border sends the same warning (`low_disk_space_warning`), **also with space left**, unlike vanilla: the disk, its permissions or the storage are broken either way, and the client has no other packet for it.
- Operators of level 3 or higher are warned, at most once a minute, and again while the trouble goes on. With none online the warning waits.
- The metric `minecraft.save.failures` counts failures and `minecraft.storage.available` shows the fullest disk.
- A world border that was not written is written again later.
- After the last save of a stop, the kernel logs what storage does not have, and the binary exits with status 1.

## Consequences

An operator may see "low disk space" when the cause is another one; the log names it. A service manager that restarts on a failed exit also restarts after a stop that lost data.
