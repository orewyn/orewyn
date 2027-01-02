# ADR-3744. A management client runs pregeneration by world ID

## Context

An admin or a panel needs to generate a world ahead of its players without a plugin ([ADR-0334](ADR-0334-pregeneration.md)). Vanilla has no method for it.

## Decision

- **Methods.** `orewyn:pregeneration` lists the runs, and `/start`, `/pause`, `/resume` and `/cancel` change them ([ADR-3740](ADR-3740-orewyns-own-management-methods.md)). Each names a world by ID and answers with the runs after it.
- **Same runs.** A call is an input of a tick and uses the runs of the command and of `host:instance/pregeneration`, so a replay needs no network.
- **One radius limit.** A radius is 1 to 1,000,000 blocks for the command, for plugins and for clients. Plugins had no limit before.
- **Notifications.** `pregeneration/progress` comes only when more chunks are done, at most every 5 seconds of wall time for a run, and when the instance pauses a run. `pregeneration/ended` says whether the run finished or was cancelled, whoever ran it.

## Consequences

A run that finished stays in the list until a save holds its chunks. A client that pauses or resumes learns it from the answer; another client learns it from the list.
