# Loam anti-cheat

Preview: this API changes before 0.7.3.

The first-party anti-cheat for Loam, built on the Rust SDK. It is two plugin packages, so an admin can run each where it fits:

| Package | Plugin ID | Runs on | Scope | What it does |
|---|---|---|---|---|
| `gate/` | `anticheat:gate` | game instance or proxy | instance | Refuses logins from bot attacks before they reach play |
| `movement/` | `anticheat:movement` | game instance | instance or world | Checks each player's position and look once a tick; sets cheaters back and kicks repeat offenders |

The design, and what the host must offer before the anti-cheat can do more, is in [docs/design/anticheat.md](../../docs/design/anticheat.md). The decision is [ADR 0112](../../docs/adr/0112-the-anticheat-as-sdk-plugins.md).

## Build, test, install

```sh
cd plugins/anticheat/movement   # or gate
cargo loam build                # writes target/loam/loam-anticheat-movement.wasm
cargo loam test
cp target/loam/loam-anticheat-movement.wasm /path/to/instance/plugins/
```

`cargo xtask check` runs clippy and `cargo loam test` on both packages. To run the movement checks once per world, set `scope = "world"` in `[plugins."anticheat:movement"]` of the instance config.

## The checks

The ideas come from open-source anti-cheats and anti-bot plugins (Grim, NoCheatPlus, Sonar and others). Those are GPL-3.0 and Loam is MIT, so no code is copied: each check is written here from a public description of the idea.

| Check | Catches | How | False positives |
|---|---|---|---|
| gate: burst | Reconnecting bots, account hoppers | A fourth login from one address within 5 seconds is refused | Several players behind one NAT joining at once |
| gate: flood | Bot attacks | More than 10 logins in 5 seconds starts a one-minute lockdown; only names that got in before may join, and every attempt extends it | New players during an attack wait a minute |
| movement: pitch | Modified clients ("bad packets") | Vanilla clamps the pitch to ±90°; a larger one is flagged | None known |
| movement: speed | Speed, fly, blink, teleport | More than the player's limit in one tick, unless the player changed world. The limit comes from the abilities: 5 blocks for a player who may not fly (above a fall's terminal speed), 10 for one who may fly at the vanilla fly speed, scaled up with a faster fly speed | Server-side speed boosts that do not change the abilities; see the limits |
| movement: aim | Aimbots, kill aura, smooth aim assist | A mouse turns the pitch in whole steps of `(s·0.6+0.2)³·1.2°`. Three windows of 20 pitch changes in a row whose common step is smaller than any sensitivity allows are flagged | The cinematic camera and mods that smooth the mouse |

A pitch or speed flag sets the player back to the last good position (`ctx.teleport`); the host drops the client's moves until it confirms, so the cheat never moves the player. The fifth pitch or speed flag kicks the player (`ctx.kick`). An aim flag only alerts, because the cinematic camera can look like computed aim. Every flag is logged as a warning and, at most once in two seconds, sent to the flagged player as a system message. The login gate refuses with a reason the player reads, and logs a warning.

## Limits today

- The speed limit is a ceiling from the abilities, not a prediction. A vanilla movement prediction replaces it once movement exists (0.2.0).
- The host samples positions once a tick, so checks that count packets (timer, blink by packet hold) cannot run yet.
- There is no list of staff yet (0.2.4), so the flagged player reads the alert.
- The test harness does not confirm setbacks, so a scenario cannot move a player after one; the kick after five flags is covered by unit tests only.
- `anticheat:movement` declares world scope only: all its state is in a component, so region scope would be safe too, but the test harness places players at region scope with client moves, which the speed check rightly flags.
- The gate keeps known names in memory: a restart forgets them.
