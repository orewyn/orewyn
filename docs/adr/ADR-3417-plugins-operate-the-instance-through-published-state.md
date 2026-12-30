# ADR-3417. Plugins operate the instance through published state

## Context

`/backup`, `/pregenerate` and `/profiler` leave Orewyn for a plugin ([#3412](https://github.com/orewyn/orewyn/issues/3412)). A backup ends many ticks later, a run takes hours, and what each shows depends on the clock or on files, which a replay does not have.

## Decision

`host:instance` has three interfaces, `backups`, `pregeneration` and `profiler`, each with a permission of its own. A change is queued as other changes of the instance are, and the functions that stay in the kernel do it. A plugin reads their state as it stood when the tick began, and polls it: there is no event for the end of a backup or a run. A recording keeps that state in each tick in which it changed, and a replay gives plugins what the recording kept.

## Consequences

- A plugin that waits for a backup watches `ended` grow. It does not learn which of two plugins started it.
- A finished run leaves `runs` once its chunks are saved, so a plugin cannot tell it from a cancelled one unless it saw `done` reach `total`.
- A change that no longer fits when it applies does nothing. A refused start of a run is a warning in the log.
- A replay makes no backup and times nothing: the names, outcomes and reports are those of the recording.
