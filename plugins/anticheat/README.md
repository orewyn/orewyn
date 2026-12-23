# orewyn anti-cheat

Preview: this API changes before 0.7.3.

The first-party anti-cheat for orewyn, built on the Rust SDK. It is one plugin, `anticheat:core`, with three features that a setting turns off one by one ([ADR 0470](../../docs/adr/0470-a-self-learning-anti-cheat.md), [ADR 0471](../../docs/adr/0471-one-anti-cheat-plugin-and-its-settings.md)):

| Feature | Setting | Runs on | What it does |
|---|---|---|---|
| Login gate | `gate` | game instance or proxy | Refuses logins from bot attacks before they reach play |
| Client checks | `client` | game instance or proxy | Kicks cheat clients that name themselves in their brand or channels; logs spoofed brands and impossible settings |
| Movement checks | `movement` | game instance | Predicts each move from the vanilla rules and refuses the impossible ones; checks the look once a tick; kicks repeat offenders |

It runs as one copy for the instance, because the gate counts logins of all worlds. The design, and what the host must offer before the anti-cheat can do more, is in [docs/design/anticheat.md](../../docs/design/anticheat.md); the learned layer is designed in [docs/design/anticheat-learning.md](../../docs/design/anticheat-learning.md) and is not built yet.

## Install

[Install `cargo orewyn`](../../docs/guides/sdk/getting-started.md) once, then in this folder:

```sh
cargo orewyn build --release
cp target/orewyn/orewyn-anticheat.wasm /path/to/instance/plugins/
```

An instance that ran the earlier three packages (`anticheat:gate`, `anticheat:client`, `anticheat:movement`) removes them, renames their tables in `orewyn.toml` to `anticheat:core` and moves their settings into `plugins/anticheat.core/config.toml`; the settings keep their names.

## Configure

It works with no configuration, but **without `worlds`, only the default world is checked**. These are the defaults:

```toml
[plugins."anticheat:core"]
worlds = ["orewyn:*"]       # every world whose name starts with orewyn:
# Only needed with `approve-all-permissions = false`.
permissions = { approved = ["host:log/write", "host:players/read", "host:players/message", "host:clients/read", "host:clients/manage", "host:blocks/read", "host:worlds/read", "host:settings/read"] }
```

The settings are in `plugins/anticheat.core/config.toml`, which the instance writes with every key commented out:

```toml
# Features: false turns one off.
gate = true
client = true
movement = true

# Login gate
window-ticks = 100        # ticks that a login counts for (20 ticks are one second)
per-address = 3           # logins from one address in the window; 0 turns the rule off
flood = 10                # logins from all addresses in the window that start a lockdown; 0 turns it off
lockdown-ticks = 1200     # how long a lockdown lasts after the last flood
start-grace-ticks = 1200  # after a start, floods start no lockdown for this long

# Client checks
markers = []              # more names to look for in brands and channel namespaces
kick-cheat-clients = true # kick a client that names a cheat client
kick-spoofed = false      # kick a vanilla brand with mod-loader channels
kick-no-brand = false     # kick a client with no brand
kick-bad-settings = false # kick a client with impossible settings
kick-message = "Your client is not allowed on this server."

# Movement checks
predict = true            # hold each move against the vanilla rules of movement
predict-allowance = 0.3   # blocks that a player may go past the prediction in all before a setback
predict-kick-after = 10   # refused moves before a kick; 0 never kicks
max-walking = 5.0         # blocks a tick for a player who may not fly, where nothing is predicted
max-flying = 10.0         # blocks a tick at the vanilla fly speed; scales with a faster one
latency-cap-ms = 1000     # the most round trip that widens the limit; 0 turns the allowance off
kick-after = 5            # fly, pitch and speed flags before a kick; 0 never kicks
forgive-ticks = 1200      # how often one flag of each check is forgiven; 0 never forgives
setback = true            # refuse an impossible move, move a flagged player back, stop an illegal flight
aim = true                # run the aim check
alert-player = true       # tell the flagged player; the log always gets the alert
```

A key that is not set, or does not parse, keeps its default. A restart applies a change.

With the defaults, a player behind the same address as three others who joined in the last five seconds is refused and can try again. Raise `per-address` if many of your players share one address. A client finding that does not kick is still logged.

The prediction needs `physics` in the world, such as `physics = "vanilla:physics"` ([worlds](../../docs/guides/worlds.md)). In a world without it, and for players who may fly, only the limits `max-walking` and `max-flying` hold.

To try the movement checks without acting on players, set `kick-after = 0`, `predict-kick-after = 0`, `setback = false` and `alert-player = false`: each flag is then only logged.

`cargo orewyn test` in this folder runs the tests, and `cargo xtask check` runs clippy and the tests.

## The checks

The ideas come from open-source anti-cheats and anti-bot plugins (Grim, NoCheatPlus, Sonar and others). Those are GPL-3.0 and orewyn is MIT, so no code is copied: each check is written here from a public description of the idea.

| Check | Catches | How | False positives |
|---|---|---|---|
| gate: burst | Reconnecting bots, account hoppers | A fourth login from one address within 5 seconds is refused | Several players behind one NAT joining at once |
| gate: flood | Bot attacks | More than 10 logins in 5 seconds starts a one-minute lockdown; only names that got in before may join, and every attempt extends it | New players during an attack wait a minute. In the first minute after a start there is no lockdown, because every player comes back at once and no name is known yet |
| client: cheat client | Meteor, LiquidBounce, Wurst, ThunderHack and other clients that do not hide | The brand, or the namespace of a registered channel, contains a known cheat client's name (the list in `src/client/rules.rs`, from the public configs of ClientShield, Paragon and AntiSpoof). Kicks on the first tick in play | A legit mod whose name contains a listed name |
| client: spoof | Clients that hide behind a vanilla brand | Brand `vanilla` with Fabric, Forge, NeoForge or Quilt channels. Logged only, because privacy mods do this too | None: it only logs |
| client: no brand, bad settings | Bots and hand-made clients | No brand, a view distance below 2, an empty or over-long locale. Logged only | None: it only logs |
| movement: movement | Fly, hover, speed, strafe, high jump, step, spider, walking on water, elytra fly | Each move is held against what the vanilla client can do from where it was: its speed, the keys, a jump, a step, climbing, swimming, bouncing and gliding, with the collision of the world ([how](../../docs/design/anticheat.md#how-the-prediction-works)). What goes past that adds up; past 0.3 blocks the move is refused. Only for players who may not fly, in worlds with `physics` | A push that the host does not know of, such as a plugin that moves players in small steps by other means than `ctx.teleport` |
| movement: fly | Fly hacks | The client's own abilities say it flies, but the player may not fly. Sets back and turns flying off | None known |
| movement: pitch | Modified clients ("bad packets") | Vanilla clamps the pitch to ±90°; a larger one is flagged | None known |
| movement: speed | Speed, fly, blink, teleport of players whom the prediction does not judge | The client moved more than the player's limit in one tick. A teleport by the host or another plugin is not a move of the client, so it never counts. The limit comes from the abilities: 5 blocks for a player who may not fly (above a fall's terminal speed), 10 for one who may fly at the vanilla fly speed, scaled up with a faster fly speed. Each 50 ms of keep-alive round trip (up to a second) adds half the limit, because late packets arrive together | Server-side speed boosts that do not change the abilities; see the limits |
| movement: aim | Aimbots, kill aura, smooth aim assist | A mouse turns the pitch in whole steps of `(s·0.6+0.2)³·1.2°`. Three windows of 20 pitch changes in a row whose common step is smaller than any sensitivity allows are flagged | The cinematic camera and mods that smooth the mouse |

A refused move sets the client back to where it was before it, so the cheat never moves the player. The tenth one kicks (`predict-kick-after`), and one is forgiven every minute.

A fly, pitch or speed flag sets the player back to the last good position (`ctx.teleport`); the host drops the client's moves until it confirms, so the cheat never moves the player. The fifth fly, pitch or speed flag kicks the player (`ctx.kick`); one flag of each check is forgiven every minute, so rare flags from lag never add up to a kick. An aim flag only alerts, because the cinematic camera can look like computed aim. Every flag is logged as a warning and, at most once in two seconds, sent to the flagged player as a system message. The login gate refuses with a reason the player reads, and logs a warning.

## Limits today

- The prediction assumes a sprint, so a player who sneaks, eats or draws a bow at full speed passes. Hanging still in a web or a fluid passes too.
- A client that sends more moves than time allows (timer) passes: each of its moves fits. That check waits for an arrival time on the event ([next steps](../../docs/design/anticheat.md#next-steps)).
- Powder snow, bubble columns, scaffolding and moving pistons are not predicted: a move that starts in one is accepted.
- The host sends no knockback, effects, attributes or vehicles yet. Each of them needs a rule in the prediction when it comes.
- Worlds without `physics`, and players who may fly, get the distance limit only. There a lag spike longer than the last measured round trip can set an honest player back.
- The flagged player reads the alert. Alerts to operators can use `ctx.operator_level`, which came later.
- The plugin runs at instance scope, because the login gate needs it. The other features would be safe at world scope once the gate keeps its counts in the database.
- The gate keeps known names in memory: a restart forgets them.
- A brand is easy to fake, so the client check catches only clients that do not hide. Admins add markers with the `markers` setting.
- A refused login is not an observation of the test harness, so the refusals of the gate are covered by unit tests only.
