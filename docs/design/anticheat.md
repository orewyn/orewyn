# Anti-cheat

Status: the login gate, the client checks, the tick-sampled movement checks and the movement prediction exist in one plugin, `anticheat:core` ([ADR 0470](../adr/0470-a-self-learning-anti-cheat.md), [ADR 0471](../adr/0471-one-anti-cheat-plugin-and-its-settings.md)), with setback and kick through `host:clients` ([ADR 0111](../adr/0111-host-clients-and-the-setback-rule.md)) ([plugins/anticheat](../../plugins/anticheat/README.md), [ADR 0151](../adr/0151-the-anticheat-as-sdk-plugins.md), [ADR 0460](../adr/0460-predictive-movement-checks.md)). The checks on swings, digging and placing are not built. "Needs" below names what a check still waits for.

## Goal

Stop cheats at the source: refuse the action before it changes the world, not punish it after. A plugin cannot see packets ([ADR 0006](../adr/0006-one-protocol-variant-behind-the-edge.md)), so "at the source" means a cancellable decision on a neutral event that the edge raises for each client action. The anti-cheat is an SDK plugin, so it runs the same on a game instance and, for the parts that need no world, on a proxy.

## Layers

| Layer | Where | Runs on | Blocks by |
|---|---|---|---|
| Login gate | `orewyn:player/login` | proxy or game | Cancelling the login |
| Client checks | client info (brand, channels, settings) | proxy or game | Kicking on the first tick in play (exists) |
| Movement | each movement packet | game | Cancelling the move, which sets the player back, and kicking (exists) |
| Interaction | attack, use, dig, place, slot | game | Cancelling the action (dig and use-on-block events exist, not used yet; attack needs 0.3.1) |
| Statistics | tick systems over components | game | Alerts and kicks over many ticks |

The login gate, the client checks, the movement checks and the statistics on aim exist today.

## What current cheat clients do, and what catches it

The open-source anti-cheats (Grim, NoCheatPlus, Vulcan's public docs, Sonar for bots) agree on these patterns. Each row names what the host must offer before orewyn can check it.

| Pattern | Clients and modules | Check | Needs |
|---|---|---|---|
| Bot floods, reconnect spam | Bot tools, crash bots | Login gate: bursts per address, lockdown on floods | Exists |
| Pitch past ±90° | Kill aura, derp, crashers | Pitch range | Exists (tick-sampled) |
| Teleport, blink, fast fly | Fly, speed, blink, freecam leaks | Prediction of each move; for a player who may fly, distance per tick against a limit from the abilities | Exists |
| Computed rotations | Aimbot, kill aura, aim assist | Sensitivity step (GCD) of pitch changes | Exists (tick-sampled) |
| Self-announcing clients | Meteor, Wurst, LiquidBounce and others register channels or send a brand; a vanilla brand with Fabric channels is a spoof | Brand and `minecraft:register` lists | Exists; translation-key probes need signs (0.2.1) |
| Fly without permission | Fly hacks that set the client's abilities | The client's flying flag against `may_fly` | Exists |
| Packet speed-up | Timer | Movement packets per second against the tick clock, with lag compensation | The arrival time of a move: the tick clock drops ticks under load, so counting moves by tick would flag honest players |
| Ground spoof | NoFall, criticals | `on_ground` against collision | Ready to build: the prediction knows the ground. It matters once there is fall damage (0.3.1) |
| Impossible movement | Speed, fly, high jump, step, spider, jesus, elytra fly | [Movement prediction](#how-the-prediction-works): accept only positions that the vanilla client can reach | Exists. Effects, attributes, knockback and vehicles when the host has them |
| Full speed where vanilla is slow | No slow, sneak speed | A tighter bound from the held item and the pose | The use of an item (0.2.2); `ctx.stance` exists |
| Long reach | Reach | Distance from eye to the target's hit box, at the target's position the client saw | Attack event, entity positions (0.3.0, 0.3.1), latency |
| Multi-target and through-wall hits | Kill aura | Hit angle, line of sight, targets per tick | Attack event, ray casts (0.3.1) |
| Click patterns | Autoclicker | Clicks per second, spread and kurtosis of the intervals | Ready to build: `orewyn:player/swing` with `seq` |
| Fast or impossible building | Scaffold, fast place, nuker, fast break | Placement against look direction, break time against the tool | Block changes (0.2.1), held item (0.2.2); the dig and use-on-block events exist |
| Inventory while moving | Inventory move, auto armour | Clicks while the inventory is closed | Container events (0.2.2) |

## How the prediction works

The movement checks keep, for each player, the position and what the last move leaves of its speed. For each `orewyn:player/move` they ask which moves the vanilla client can make from there ([ADR 0460](../adr/0460-predictive-movement-checks.md)). They read only what the instance knows: blocks (`ctx.blocks`), collision (`ctx.collide`), and whether the player glides (`ctx.stance`).

| Part | Rule | Compared |
|---|---|---|
| Sideways | The carried speed plus the push of the keys along the yaw, for the best of eight directions; sprinting is assumed. The push and the drag depend on the block under the feet (ice, slime), on air or fluid, and on a jump. | On each axis anywhere from zero to that sum: whatever slows a player is allowed |
| In the air | `(speed - 0.08) * 0.98`, then collision | Exact, both ways |
| From the ground | A jump of 0.42, or a step of 0.6 found by collision | Exact. The ground is the one that collision finds, not the one that the client claims |
| Climbing | Up 0.1176, down 0.15 | Anything between |
| Water and lava | The swim keys, the look of a swimmer, a current, a hop at a wall that is there | Up only: sinking is free |
| Slime, beds | Up to the speed of the fall that ended there | Anything below |
| Webs, berry bushes, honey | They hold a player back | Anything between nothing and the usual |
| Elytra | The glide formula of the client | At most that speed on each axis |

The attempt that comes closest decides what the player did, and with it the speed of the next move. A move within 0.001 blocks fits. The distance past that is a debt: each move that fits pays back 0.001 blocks, and past `predict-allowance` the move is cancelled, the client is set back and the debt starts again.

Three things look like a cheat and are not, so the plugin knows them:

- **A move without a packet.** The client sends nothing for a tick in which it moved less than 0.0002 blocks. Where that is possible, the tick after it is allowed too.
- **A block that the instance does not have yet.** A client stands on a block in the tick in which it places it. A move that did not fit is judged again in the next tick, and if it fits then, the debt is taken back.
- **A block that the client does not know to be gone.** If the last good move no longer fits, the blocks changed, and a wrong height is forgiven for one round trip (`latency-cap-ms` at most).

The modules in `plugins/anticheat/src/movement/predict` know nothing of the host. The courses in `crates/orewyn/tests/movement` are walks of the vanilla player, and every one of their moves has to fit with no allowance.

### What it costs

About 9 µs for each judged move, measured in a whole instance ([figures](performance.md#the-anti-cheat-predicts-each-move-020)). A move asks the host two or three questions: the materials around the feet, how far the box gets for each way that the player may have moved, and sometimes whether it stands.

## Latency

A real player is behind by their round trip. Grim-style anti-cheats send a ping (or transaction) with each world change and accept the client's actions against the state it had seen when it answered. Without it every threshold must be loose. `ctx.latency` gives the round trip, and `ctx.ping` with `orewyn:player/pong` lets a plugin bracket a change ([ADR 0132](../adr/0132-client-events.md)). The movement checks use only the round trip so far, to forgive changed blocks and to widen the distance limit.

## Host and SDK gaps

These were reported while building the first version. They belong on the critical path, not in the anti-cheat.

1. Done: kick, setback, game mode and abilities (`host:clients`, ADR 0111). Effects are still missing.
2. Done: a cancellable event for each movement packet (`orewyn:player/move`, ADR 0132). The movement checks judge each move, and tell a move of the client from one of the host.
3. Done: client info (brand, registered channels, settings) and the keep-alive round trip (`ctx.client_info`, `ctx.latency`).
4. Done: a ping and its answer (`ctx.ping`, ADR 0132).
5. Done: arm swing, dig, place, held slot and payload events ([ADR 0127](../adr/0127-interaction-and-payload-events.md)). Attack and use entity are missing (0.3.1).
6. Done: plugin settings (`ctx.setting`, ADR 0116). Every threshold and action of the anti-cheat is a setting.
7. Done: `ctx.operator_level` ([ADR 0129](../adr/0129-operator-levels.md)). Staff alerts do not use it yet.
8. Test harness: `.at_every_declared_scope()` sets the scope of every plugin of the package; region placement uses client moves; a refused login is not an observation. Done: setbacks are confirmed, a scenario sets brands, channels and settings, and a kick is an observation.
9. A package with several plugins must request, for each plugin, every permission that any of them imports.

10. Done: collision and the pose of a player for plugins (`ctx.collide`, `ctx.stance`, ADR 0460).
11. An arrival time on `orewyn:player/move`, for the timer check.

## Next steps

1. The timer check, with the arrival time: one move for each 50 ms, with credit for a late connection.
2. Click patterns from `orewyn:player/swing`.
3. Alerts to operators instead of the flagged player.
4. Ask the host for the blocks and the collision of all moves of a batch in one call, if the cost of the calls matters with many players.
5. Tell the prediction about each push that the host learns to send: knockback, effects, attributes, vehicles.
6. The learned layer, for cheats whose every action is legal: [anticheat-learning.md](anticheat-learning.md) ([ADR 0470](../adr/0470-a-self-learning-anti-cheat.md)).
