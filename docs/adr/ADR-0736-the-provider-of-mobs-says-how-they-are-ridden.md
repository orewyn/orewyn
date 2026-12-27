# ADR-0736. The provider of mobs says how they are ridden

## Context

A plugin runs the mobs of a world ([ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)) and must be able to make one a mount ([#2110](https://github.com/orewyn/orewyn/issues/2110)). A vanilla client moves its mount by itself, so the instance can only check what the client says.

## Decision

`MobType` of `orewyn:mobs/api` carries an optional `Mount`: its seats, the item that saddles it, the item that the rider who steers must hold, its speed, its jump strength and, for one that flies, its flying speed. A player saddles it and gets on with the use key, in the core. The core sends the speeds as the attributes `movement_speed`, `jump_strength` and `flying_speed` of the entity, and takes the moves of the client of the rider who steers. While a client steers, the kernel does not move the mob. `MobSense` names the riders, and `MobAction.throws` throws them off.

A move is refused, and the client put back, when it goes into blocks, goes more than 10 blocks from where the mount is, spends more than the mount's budget of distance, or rises higher than its jump above where it last stood or swam. The budget fills each tick with 2.5 blocks for each point of speed (20 for each point of flying speed) plus 0.1, and holds at most 10 ticks of it and 1 block, so that a client that lags is not refused.

## Consequences

- Which types a client can steer is fixed in the client: horses and their kin and camels when saddled, pigs and striders when saddled and the rider holds their item, happy ghasts with a harness. Another type can be a mount, but its riders only sit.
- Whether a mount walks on lava, or how it swims, is the client's physics for the type. The core counts lava and water as footing.
- The limits are generous: a changed client can go up to about 15 % faster than a vanilla horse, and can use the reserve at once.
- A mount takes no fall damage from a ride, and a dispenser saddles only the types that it saddles in vanilla.
- The byte forms of `MobType`, `MobBatch` and `MobAnswer` changed, so providers must be built again.
