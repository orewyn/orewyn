# ADR-0780. A scenario restarts its instance, and its players leave and join again

## Context

A plugin author tests what a player gets on joining again, and after a restart. A scenario joined every player once, in one tick ([ADR-0105](ADR-0105-the-harness-files-observations-by-tick.md)), and ran one instance.

## Decision

`Action::Leave` closes the player's connection. `Action::Join` connects the player again, or lets in one that no `Scenario::player` names. `Scenario::restart_at(step)` has the players leave, stops the instance and starts another on the same config, saved worlds, plugin folder and database, and the players who were there join it. A run with a restart saves every world with `vanilla:anvil`, not only the default one ([ADR-0519](ADR-0519-a-scenario-that-keeps-its-players-saves-its-default-world.md)).

All of it happens while the loop holds before the step ([ADR-0723](ADR-0723-the-harness-runs-in-lockstep.md)). The harness waits until the edge has queued each leave. A join runs one tick to answer the login, and the next tick takes the player, so it is the same tick in every run. All joins of a step share these ticks and come after its other actions. What a player sees from then on is recorded under that step, also while a restarted instance warms up.

## Consequences

- A player who joins at a step acts again from the next one. A scenario that says otherwise fails.
- The players leave before the instance stops, so plugins hear each leave and no plugin sees players at the stop. A crash is not tested.
- Ticks start at 0 again after a restart. The steps go on.
- A failed run keeps the replay of its last instance only.
