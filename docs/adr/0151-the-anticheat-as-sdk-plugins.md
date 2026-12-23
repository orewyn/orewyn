# 0151. The anti-cheat as SDK plugins

Status: accepted; the split into three packages is replaced by [0470](0470-a-self-learning-anti-cheat.md)

## Context

The owner asked for an anti-cheat that runs on a proxy or a game instance, borrows the checks of other open-source anti-cheats, and blocks cheats at the source. It is core to adoption but not on the critical path, so it must not change the host. Only the edge knows packets ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)). Today a plugin sees the login, the join, world moves and the tick-sampled `host:player/position`. The best-known open-source anti-cheats are GPL-3.0; orewyn is MIT.

## Decision

- The anti-cheat is first-party SDK plugins in `plugins/anticheat/`, not code in the edge or the kernel. It uses only what any plugin author has, so its gaps are the SDK's gaps, reported on the critical path ([design](../design/anticheat.md)).
- Three packages: `gate` (`anticheat:gate`, login, roles game and proxy, instance scope), `client` (`anticheat:client`, client info on the first tick in play, roles game and proxy, world-safe) and `movement` (`anticheat:movement`, a tick system, game only, world-safe). Separate packages because the test harness sets one scope for every plugin of a package, and because the host checks each plugin of a package against all of the package's imports.
- Each check is a plain function over plain data in its own module, tested natively; the plugin file only joins it to the host. Scenario tests assert what a player sees.
- Every threshold and action is a plugin setting with a default ([ADR 0116](0116-plugin-settings.md)); the defaults are the values of this ADR, and the README lists the keys.
- Ideas are reimplemented from public descriptions. No code is copied from GPL projects.
- A pitch or speed flag sets the player back with `host:clients` ([ADR 0111](0111-host-clients-and-the-setback-rule.md)), and the fifth one kicks. One flag of each check is forgiven every minute, so rare flags from lag do not add up to a kick. An aim flag only alerts, because the cinematic camera can look like computed aim. The gate cancels the login. The client check kicks only a client that names a known cheat client; a spoofed brand, no brand or an impossible setting is logged, because privacy mods spoof too.
- Only a move of the client is judged. The movement plugin reacts to `orewyn:player/move` ([ADR 0132](0132-client-events.md)); a position that changed without one is a teleport by the host or another plugin, and is kept.
- For the first minute after a start the gate starts no lockdown: every player comes back at once, and no name is known yet.
- Each package is its own crate, like a crate from `cargo orewyn new`. `cargo xtask templates`, part of `cargo xtask check`, runs clippy and `cargo orewyn test` on each, and the layering check limits them to the SDK crates. Each states the lint table and the `clippy.toml` lines of the workspace, and the coding standards check compares them.

## Consequences

- The anti-cheat grows as the host adds events, without changes to the host for its sake.
- Today it blocks bot floods at login, sets back and kicks on impossible pitch and distance, and warns on computed aim. The events of 0.0.12 landed after the first version; the checks on them are the next step and need no new decision. Movement prediction and reach wait for the host.
- It merges now, opt-in: nothing loads it unless an admin installs the package.
- `cargo xtask check` takes longer: three more packages build and test.
