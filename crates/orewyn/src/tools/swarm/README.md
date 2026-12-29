# tools::swarm

The simulated players of the integration tests: one async task each, on the test client, driving a running instance over the protocol (cargo feature `swarm`). It is test support, not a benchmark: load tests of a server are [gauge](https://github.com/orewyn/gauge).

- `Swarm::run(addr, &Load, players)` runs a behaviour and returns what the players saw (`Observed`): who reached play, who was disconnected and why, status answers, decode failures and how late the steps ran. `Observed::invalid` says when the swarm, not the instance, was the bottleneck.
- A `Load` names a behaviour, how the players arrive, a seed and the length of the run. The schedule of a player is a pure function of the load and the player's index.
- A `Behaviour` is a script of steps (`join`, `leave`, `ping`, `wait`, `send`, `move`, `repeat`) on ticks of 50 ms. The built-in ones are in `behaviours/`.
- `Swarm::new().verify_codecs(true)` also checks that every packet received decodes and encodes again to the same bytes.

It knows Java packets only through `orewyn-testclient`.
