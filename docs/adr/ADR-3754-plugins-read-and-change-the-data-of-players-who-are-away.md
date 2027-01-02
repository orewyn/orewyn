# ADR-3754. Plugins read and change the data of players who are away

## Context

`host:nbt` reaches an entity or an online player, so admin tools cannot see or change the inventory of someone who has left. Such data is more sensitive than what is in the world, and a join can arrive while it is changed.

## Decision

- `host:nbt` gets two interfaces, `player-read` and `player-write`, which name a player by UUID and have permissions of their own. `host:nbt/read` and `write` stay as they are, so no plugin that has them reaches more than before.
- For a player who is online the call is that of [ADR-0727](ADR-0727-plugins-read-and-change-data-as-nbt.md). For one who is away, the player store runs it beside the ticks, on the compound of the player file, and the answer comes in a later tick. The recording holds that answer.
- The thread of the player files runs the calls of a player in the order asked. A load of the player waits for them, and what was read ahead for a login is dropped.
- With a service instance, the instance claims the player without asking whoever holds them to give them up, changes the held data and releases it. A call is refused while another instance holds the player, or once the player is joining here.
- A change is written only if a player can be read from the result.

## Consequences

- A change has no answer, as the other changes of `host:nbt` have none. A plugin reads the data again to know that it was made.
- A join waits for the disk while a change of that player runs.
- A change is refused while the last save of the player failed and waits, as the save would write over it.
- Statistics and advancements are other files, which these calls do not reach.
