# Loam anti-cheat

Preview: this API changes before 0.7.3.

The first-party anti-cheat for Loam, built on the Rust SDK. It is three plugin packages, so an admin can run each where it fits:

| Package | Plugin ID | Runs on | Scope | What it does |
|---|---|---|---|---|
| `gate/` | `anticheat:gate` | game instance or proxy | instance | Refuses logins from bot attacks before they reach play |
| `client/` | `anticheat:client` | game instance or proxy | instance or world | Kicks cheat clients that name themselves in their brand or channels; logs spoofed brands and impossible settings |
| `movement/` | `anticheat:movement` | game instance | instance or world | Checks each player's position and look once a tick; sets cheaters back and kicks repeat offenders |

The design, and what the host must offer before the anti-cheat can do more, is in [docs/design/anticheat.md](../../docs/design/anticheat.md). The decision is [ADR 0149](../../docs/adr/0149-the-anticheat-as-sdk-plugins.md).

## Build, test, install

```sh
cd plugins/anticheat/movement   # or gate, or client
cargo loam build                # writes target/loam/loam-anticheat-movement.wasm
cargo loam test
cp target/loam/loam-anticheat-movement.wasm /path/to/instance/plugins/
```

`cargo xtask check` runs clippy and `cargo loam test` on all three packages. To run the movement checks once per world, set `scope = "world"` in `[plugins."anticheat:movement"]` of the instance config.

## Settings

Each plugin reads its own table in the instance config ([plugin settings](../../docs/guides/plugins.md#plugin-settings)). A key that is not set, or does not parse, keeps its default. A restart applies a change.

```toml
[plugins."anticheat:gate".settings]
window-ticks = 100        # ticks that a login counts for
per-address = 3           # logins from one address in the window; 0 turns the rule off
flood = 10                # logins from all addresses in the window that start a lockdown; 0 turns it off
lockdown-ticks = 1200     # how long a lockdown lasts after the last flood
start-grace-ticks = 1200  # after a start, floods start no lockdown for this long

[plugins."anticheat:client".settings]
markers = ["myhack"]      # more names to look for in brands and channel namespaces
kick-cheat-clients = true # kick a client that names a cheat client
kick-spoofed = false      # kick a vanilla brand with mod-loader channels
kick-no-brand = false     # kick a client with no brand
kick-bad-settings = false # kick a client with impossible settings
kick-message = "Your client is not allowed on this server."

[plugins."anticheat:movement".settings]
max-walking = 5.0         # blocks a tick for a player who may not fly
max-flying = 10.0         # blocks a tick at the vanilla fly speed; scales with a faster one
latency-cap-ms = 1000     # the most round trip that widens the limit; 0 turns the allowance off
kick-after = 5            # fly, pitch and speed flags before a kick; 0 never kicks
forgive-ticks = 1200      # how often one flag of each check is forgiven; 0 never forgives
setback = true            # move a flagged player back, and stop an illegal flight
aim = true                # run the aim check
alert-player = true       # tell the flagged player; the log always gets the alert
```

## The checks

The ideas come from open-source anti-cheats and anti-bot plugins (Grim, NoCheatPlus, Sonar and others). Those are GPL-3.0 and Loam is MIT, so no code is copied: each check is written here from a public description of the idea.

| Check | Catches | How | False positives |
|---|---|---|---|
| gate: burst | Reconnecting bots, account hoppers | A fourth login from one address within 5 seconds is refused | Several players behind one NAT joining at once |
| gate: flood | Bot attacks | More than 10 logins in 5 seconds starts a one-minute lockdown; only names that got in before may join, and every attempt extends it | New players during an attack wait a minute. In the first minute after a start there is no lockdown, because every player comes back at once and no name is known yet |
| client: cheat client | Meteor, LiquidBounce, Wurst, ThunderHack and other clients that do not hide | The brand, or the namespace of a registered channel, contains a known cheat client's name (the list in `client/src/client.rs`, from the public configs of ClientShield, Paragon and AntiSpoof). Kicks on the first tick in play | A legit mod whose name contains a listed name |
| client: spoof | Clients that hide behind a vanilla brand | Brand `vanilla` with Fabric, Forge, NeoForge or Quilt channels. Logged only, because privacy mods do this too | None: it only logs |
| client: no brand, bad settings | Bots and hand-made clients | No brand, a view distance below 2, an empty or over-long locale. Logged only | None: it only logs |
| movement: fly | Fly hacks | The client's own abilities say it flies, but the player may not fly. Sets back and turns flying off | None known |
| movement: pitch | Modified clients ("bad packets") | Vanilla clamps the pitch to ±90°; a larger one is flagged | None known |
| movement: speed | Speed, fly, blink, teleport | The client moved more than the player's limit in one tick. A teleport by the host or another plugin is not a move of the client, so it never counts. The limit comes from the abilities: 5 blocks for a player who may not fly (above a fall's terminal speed), 10 for one who may fly at the vanilla fly speed, scaled up with a faster fly speed. Each 50 ms of keep-alive round trip (up to a second) adds half the limit, because late packets arrive together | Server-side speed boosts that do not change the abilities; see the limits |
| movement: aim | Aimbots, kill aura, smooth aim assist | A mouse turns the pitch in whole steps of `(s·0.6+0.2)³·1.2°`. Three windows of 20 pitch changes in a row whose common step is smaller than any sensitivity allows are flagged | The cinematic camera and mods that smooth the mouse |

A fly, pitch or speed flag sets the player back to the last good position (`ctx.teleport`); the host drops the client's moves until it confirms, so the cheat never moves the player. The fifth fly, pitch or speed flag kicks the player (`ctx.kick`); one flag of each check is forgiven every minute, so rare flags from lag never add up to a kick. An aim flag only alerts, because the cinematic camera can look like computed aim. Every flag is logged as a warning and, at most once in two seconds, sent to the flagged player as a system message. The login gate refuses with a reason the player reads, and logs a warning.

## Limits today

- The speed limit is a ceiling from the abilities, not a prediction. A vanilla movement prediction replaces it once movement exists (0.2.0).
- The checks look at the position once a tick. Checks that count packets (timer, blink by packet hold) can be built on `loam:player/move` now; they are the [next step](../../docs/design/anticheat.md#next-steps).
- A lag spike longer than the last measured round trip can set an honest player back.
- The flagged player reads the alert. Alerts to operators can use `ctx.operator_level`, which came later.
- `anticheat:movement` declares world scope only: all its state is in a component, so region scope would be safe too, but the test harness places players at region scope with client moves, which the speed check rightly flags.
- The gate keeps known names in memory: a restart forgets them.
- A brand is easy to fake, so the client check catches only clients that do not hide. Admins add markers with the `markers` setting.
- The latency allowance uses the round trip as a stand-in for jitter; a limit for each packet replaces it.
- A refused login is not an observation of the test harness, so the refusals of the gate are covered by unit tests only.
