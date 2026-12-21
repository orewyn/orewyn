# World storage and sharding

## World storage

World storage is an exclusive slot for each world. The default foundation is vanilla:anvil.

| Format | Description | Use | Milestone |
|---|---|---|---|
| Anvil | Standard Java region files (.mca) | Default. Standard Java worlds. | 0.1.0 |
| Polar | Compact format, loaded into memory | Minigame templates | 0.8.0 |
| Slime | Compact format, loaded into memory | Minigame templates | 0.8.1 |
| Linear | Compressed region files | Large survival worlds | 0.8.2 |
| Bedrock LevelDB | Bedrock world format | Bedrock worlds | After v1 |
| Database | Chunks in a database | Sharding | After v1 |

- The core chunk model is independent of format. Storage foundations convert to and from it.
- A separate world-upgrade foundation upgrades old Anvil chunk data (by DataVersion) before load. Anvil support does not include upgrades.

Planned build order: the chunk model, generation, storage and lighting contracts, the vanilla overworld and Anvil in [0.1.0](../milestones/0.1.0.md); the Nether in [0.1.1](../milestones/0.1.1.md); the End in [0.1.2](../milestones/0.1.2.md); templates and copy-on-write temporary worlds in [0.1.3](../milestones/0.1.3.md); the upgrade foundation, from 1.18 on, in [0.1.4](../milestones/0.1.4.md); structures in [0.1.5](../milestones/0.1.5.md).

## Sharding

Sharding is an optional foundation. It is not in v1 and it is off by default. The core API includes its rules from v1, so plugins at world or region scope need no change when sharding arrives.

Rules in the core API from v1:

- Instance-scope state stays on one instance. A sharded world needs its plugins at world or region scope, or their state in components and cluster services.
- An effect across a region border is a message. It arrives at the next tick.
- All component data is serialisable.

The sharding foundation adds:

- A region owner on another game instance, and a network transport.
- Fixed shard borders.
- Border handover: the proxy changes the game instance for the player. The client does not see the change, because the proxy holds the client view.
- Entity copies near borders, so players see across the border.
- Database storage for worlds, and cluster services for shared state.

Without sharding, one owner holds all regions. Messages stay in memory. There is no network hop.
