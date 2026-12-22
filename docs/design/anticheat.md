# Anti-cheat

Status: the login gate, the client checks and the tick-sampled movement checks exist, with setback and kick through `host:clients` ([ADR 0111](../adr/0111-host-clients-and-the-setback-rule.md)) ([plugins/anticheat](../../plugins/anticheat/README.md), [ADR 0149](../adr/0149-the-anticheat-as-sdk-plugins.md)). The events of [0.0.12](../milestones/0.0.12.md) (each move, pings, swings, digging, placing) have landed since; the checks that use them are the next step. "Needs" below names what a check still waits for.

## Goal

Stop cheats at the source: refuse the action before it changes the world, not punish it after. A plugin cannot see packets ([ADR 0006](../adr/0006-one-protocol-variant-behind-the-edge.md)), so "at the source" means a cancellable decision on a neutral event that the edge raises for each client action. The anti-cheat is a set of SDK plugins, so it runs the same on a game instance and, for the parts that need no world, on a proxy.

## Layers

| Layer | Where | Runs on | Blocks by |
|---|---|---|---|
| Login gate | `loam:player/login` | proxy or game | Cancelling the login |
| Client checks | client info (brand, channels, settings) | proxy or game | Kicking on the first tick in play (exists) |
| Movement | each movement packet | game | Setting the player back and kicking (exists, tick-sampled); cancelling each move (`loam:player/move` exists, not used for this yet) |
| Interaction | attack, use, dig, place, slot | game | Cancelling the action (dig and use-on-block events exist, not used yet; attack needs 0.3.1) |
| Statistics | tick systems over components | game | Alerts and kicks over many ticks |

The login gate, the client checks, the tick-sampled movement checks with setback and kick, and the statistics exist today.

## What current cheat clients do, and what catches it

The open-source anti-cheats (Grim, NoCheatPlus, Vulcan's public docs, Sonar for bots) agree on these patterns. Each row names what the host must offer before Loam can check it.

| Pattern | Clients and modules | Check | Needs |
|---|---|---|---|
| Bot floods, reconnect spam | Bot tools, crash bots | Login gate: bursts per address, lockdown on floods | Exists |
| Pitch past ±90° | Kill aura, derp, crashers | Pitch range | Exists (tick-sampled) |
| Teleport, blink, fast fly | Fly, speed, blink, freecam leaks | Distance per tick against a limit from the abilities, then setback | Exists, coarse |
| Computed rotations | Aimbot, kill aura, aim assist | Sensitivity step (GCD) of pitch changes | Exists (tick-sampled) |
| Self-announcing clients | Meteor, Wurst, LiquidBounce and others register channels or send a brand; a vanilla brand with Fabric channels is a spoof | Brand and `minecraft:register` lists | Exists; translation-key probes need signs (0.2.1) |
| Fly without permission | Fly hacks that set the client's abilities | The client's flying flag against `may_fly` | Exists |
| Packet speed-up | Timer | Movement packets per second against the tick clock, with lag compensation | Ready to build: `loam:player/move`, `ctx.ping` |
| Ground spoof | NoFall, criticals | `on_ground` against collision | Collisions (0.2.0); the flag exists |
| Impossible movement | Speed, fly, step, jesus, no slow | Vanilla movement prediction: replay the player's possible inputs and accept only reachable positions | Effects, collisions (0.2.0) |
| Long reach | Reach | Distance from eye to the target's hit box, at the target's position the client saw | Attack event, entity positions (0.3.0, 0.3.1), latency |
| Multi-target and through-wall hits | Kill aura | Hit angle, line of sight, targets per tick | Attack event, ray casts (0.3.1) |
| Click patterns | Autoclicker | Clicks per second, spread and kurtosis of the intervals | Ready to build: `loam:player/swing` with `seq` |
| Fast or impossible building | Scaffold, fast place, nuker, fast break | Placement against look direction, break time against the tool | Block changes (0.2.1), held item (0.2.2); the dig and use-on-block events exist |
| Inventory while moving | Inventory move, auto armour | Clicks while the inventory is closed | Container events (0.2.2) |

## Latency

A real player is behind by their round trip. Grim-style anti-cheats send a ping (or transaction) with each world change and accept the client's actions against the state it had seen when it answered. Without it every threshold must be loose. `ctx.latency` gives the round trip, and `ctx.ping` with `loam:player/pong` lets a plugin bracket a change ([ADR 0132](../adr/0132-client-events.md)). The movement checks use only the round trip so far.

## Host and SDK gaps

These were reported while building the first version. They belong on the critical path, not in the anti-cheat.

1. Done: kick, setback, game mode and abilities (`host:clients`, ADR 0111). Effects are still missing.
2. Done: a cancellable event for each movement packet (`loam:player/move`, ADR 0132). The movement checks use it to tell a move of the client from one of the host.
3. Done: client info (brand, registered channels, settings) and the keep-alive round trip (`ctx.client_info`, `ctx.latency`).
4. Done: a ping and its answer (`ctx.ping`, ADR 0132).
5. Done: arm swing, dig, place, held slot and payload events ([ADR 0127](../adr/0127-interaction-and-payload-events.md)). Attack and use entity are missing (0.3.1).
6. Done: plugin settings (`ctx.setting`, ADR 0116). Every threshold and action of the anti-cheat is a setting.
7. Done: `ctx.operator_level` ([ADR 0129](../adr/0129-operator-levels.md)). Staff alerts do not use it yet.
8. Test harness: `.at_every_declared_scope()` sets the scope of every plugin of the package, so plugins with different scopes need separate packages; region placement uses client moves; a refused login is not an observation. Done: setbacks are confirmed, a scenario sets brands, channels and settings, and a kick is an observation.
9. A package with several plugins must request, for each plugin, every permission that any of them imports.

## Next steps

In this order, because each uses only what the host has today:

1. Judge each `loam:player/move` and cancel the bad one, with a limit for each packet and a budget of one packet a tick. It replaces the latency allowance, and is the timer check at the same time.
2. Click patterns from `loam:player/swing`.
3. Alerts to operators instead of the flagged player.
