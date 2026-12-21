# Loam anti-cheat

Preview: this API changes before 0.7.3.

The first-party anti-cheat for Loam, built on the Rust SDK. It is two plugin packages, so an admin can run each where it fits:

| Package | Plugin ID | Runs on | Scope | What it does |
|---|---|---|---|---|
| `gate/` | `anticheat:gate` | game instance or proxy | instance | Refuses logins from bot attacks before they reach play |
| `movement/` | `anticheat:movement` | game instance | instance or world | Checks each player's position and look once a tick |

The design, and what the host must offer before the anti-cheat can do more, is in [docs/design/anticheat.md](../../docs/design/anticheat.md). The decision is [ADR 0102](../../docs/adr/0102-the-anticheat-as-sdk-plugins.md).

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
| movement: speed | Speed, fly, blink, teleport | More than 10 blocks in one tick, unless the player changed world | None for spectators; see the limits |
| movement: aim | Aimbots, kill aura, smooth aim assist | A mouse turns the pitch in whole steps of `(s·0.6+0.2)³·1.2°`. Three windows of 20 pitch changes in a row whose common step is smaller than any sensitivity allows are flagged | The cinematic camera and mods that smooth the mouse |

A movement flag is logged as a warning and, at most once in two seconds, sent to the flagged player as a system message. The login gate refuses with a reason the player reads, and logs a warning.

## Limits today

- Players are spectators in a void world until 0.2.0, so the speed limit is a spectator's fastest flight with room for one late packet. A movement prediction replaces it once movement exists.
- The host samples positions once a tick, so checks that count packets (timer, blink by packet hold) cannot run yet.
- There is no kick, setback or staff alert in play, so a movement flag only warns. The gate is the only check that blocks at the source today.
- `anticheat:movement` declares world scope only: all its state is in a component, so region scope would be safe too, but the test harness places players at region scope with client moves, which the speed check rightly flags.
- The gate keeps known names in memory: a restart forgets them.
