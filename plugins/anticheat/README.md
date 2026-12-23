# orewyn anti-cheat

Preview: this API changes before 0.7.3.

The first-party anti-cheat for orewyn, built on the Rust SDK. It is three plugin packages, so an admin can run each where it fits:

| Package | Plugin ID | Runs on | Scope | What it does |
|---|---|---|---|---|
| `gate/` | `anticheat:gate` | game instance or proxy | instance | Refuses logins from bot attacks before they reach play |
| `client/` | `anticheat:client` | game instance or proxy | instance or world | Kicks cheat clients that name themselves in their brand or channels; logs spoofed brands and impossible settings |
| `movement/` | `anticheat:movement` | game instance | instance or world | Predicts each move from the vanilla rules and refuses the impossible ones; checks the look once a tick; kicks repeat offenders |

The design, and what the host must offer before the anti-cheat can do more, is in [docs/design/anticheat.md](../../docs/design/anticheat.md). The decisions are [ADR 0151](../../docs/adr/0151-the-anticheat-as-sdk-plugins.md) and [ADR 0460](../../docs/adr/0460-predictive-movement-checks.md).

## Set it up

Each package has its own README with how to install and configure it:
[gate](gate/README.md), [client](client/README.md), [movement](movement/README.md).

`cargo orewyn test` in a package's folder runs its tests, and `cargo xtask check` runs clippy and
the tests on all three.

## The checks

The ideas come from open-source anti-cheats and anti-bot plugins (Grim, NoCheatPlus, Sonar and others). Those are GPL-3.0 and orewyn is MIT, so no code is copied: each check is written here from a public description of the idea.

| Check | Catches | How | False positives |
|---|---|---|---|
| gate: burst | Reconnecting bots, account hoppers | A fourth login from one address within 5 seconds is refused | Several players behind one NAT joining at once |
| gate: flood | Bot attacks | More than 10 logins in 5 seconds starts a one-minute lockdown; only names that got in before may join, and every attempt extends it | New players during an attack wait a minute. In the first minute after a start there is no lockdown, because every player comes back at once and no name is known yet |
| client: cheat client | Meteor, LiquidBounce, Wurst, ThunderHack and other clients that do not hide | The brand, or the namespace of a registered channel, contains a known cheat client's name (the list in `client/src/client.rs`, from the public configs of ClientShield, Paragon and AntiSpoof). Kicks on the first tick in play | A legit mod whose name contains a listed name |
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
- `anticheat:movement` declares world scope only: all its state is in a component, so region scope would be safe too, but the test harness places players at region scope with client moves, which the speed check rightly flags.
- The gate keeps known names in memory: a restart forgets them.
- A brand is easy to fake, so the client check catches only clients that do not hide. Admins add markers with the `markers` setting.
- A refused login is not an observation of the test harness, so the refusals of the gate are covered by unit tests only.
