# Anti-cheat

Status: the login gate and the tick-sampled movement checks exist, with setback and kick through `host:clients` ([ADR 0111](../adr/0111-host-clients-and-the-setback-rule.md)) ([plugins/anticheat](../../plugins/anticheat/README.md), [ADR 0114](../adr/0114-the-anticheat-as-sdk-plugins.md)). Everything marked "needs" below waits for a host feature.

## Goal

Stop cheats at the source: refuse the action before it changes the world, not punish it after. A plugin cannot see packets ([ADR 0006](../adr/0006-one-protocol-variant-behind-the-edge.md)), so "at the source" means a cancellable decision on a neutral event that the edge raises for each client action. The anti-cheat is a set of SDK plugins, so it runs the same on a game instance and, for the parts that need no world, on a proxy.

## Layers

| Layer | Where | Runs on | Blocks by |
|---|---|---|---|
| Login gate | `loam:player/login` | proxy or game | Cancelling the login |
| Client checks | client info (brand, channels, settings) | proxy or game | Kicking on the first tick in play (exists) |
| Movement | each movement packet | game | Setting the player back and kicking (exists, tick-sampled); cancelling each move (needs a movement event) |
| Interaction | attack, use, dig, place, slot | game | Cancelling the action (needs interaction events) |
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
| Packet speed-up | Timer | Movement packets per second against the tick clock, with lag compensation | Per-packet movement event, latency |
| Ground spoof | NoFall, criticals | `on_ground` against collision | On-ground flag, collisions (0.2.0) |
| Impossible movement | Speed, fly, step, jesus, no slow | Vanilla movement prediction: replay the player's possible inputs and accept only reachable positions | Movement event, abilities, effects, collisions (0.2.0) |
| Long reach | Reach | Distance from eye to the target's hit box, at the target's position the client saw | Attack event, entity positions (0.3.0, 0.3.1), latency |
| Multi-target and through-wall hits | Kill aura | Hit angle, line of sight, targets per tick | Attack event, ray casts (0.3.1) |
| Click patterns | Autoclicker | Clicks per second, spread and kurtosis of the intervals | Arm-swing event with arrival order |
| Fast or impossible building | Scaffold, fast place, nuker, fast break | Placement against look direction, break time against the tool | Dig and place events (0.2.1), held item (0.2.2) |
| Inventory while moving | Inventory move, auto armour | Clicks while the inventory is closed | Container events (0.2.2) |

## Latency

A real player is behind by their round trip. Grim-style anti-cheats send a ping (or transaction) with each world change and accept the client's actions against the state it had seen when it answered. Without it every threshold must be loose. Needs: the round trip of each player, and a ping-and-answer primitive that a plugin can bracket a change with.

## Host and SDK gaps

These were reported while building the first version. They belong on the critical path, not in the anti-cheat.

1. Done: kick, setback, game mode and abilities (`host:clients`, ADR 0111). Effects are still missing.
2. A cancellable per-packet movement event: position, rotation, on-ground and collision flags (planned for 0.2.0).
3. Done: client info (brand, registered channels, settings) and the keep-alive round trip (`ctx.client_info`, `ctx.latency`).
4. A ping-and-answer primitive, so moves are checked against the tick the client had seen (0.2.0).
5. Interaction events: arm swing, dig, place, held slot (0.2.1); attack and use entity (0.3.1).
6. Done: plugin settings (`ctx.setting`, ADR 0116). Every threshold and action of the anti-cheat is a setting.
7. Staff alerts: who is an operator (0.2.4).
8. Test harness: `.at_every_declared_scope()` sets the scope of every plugin of the package, so plugins with different scopes need separate packages; region placement uses client moves; a refused login is not an observation; the simulated players do not confirm setbacks, so a scenario cannot move a player after one; a scenario cannot set a player's brand or channels, or a plugin's settings.
9. A package with several plugins must request, for each plugin, every permission that any of them imports.
