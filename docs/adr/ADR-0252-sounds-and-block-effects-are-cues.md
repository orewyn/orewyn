# ADR-0252. Sounds and block effects are cues of a tick

## Context

Players hear and see what others do to blocks. A block provider of orewyn only returns states, and the kernel applies them.

## Decision

- The kernel keeps a list of cues beside the changed blocks of each world, and sends them after the blocks at the end of the tick to the players within vanilla's range.
- A block provider says what a change sounds like (`place_sound`, `change_effect`, `break_effect`, `lid`), and adds to its `Reaction` the effects that the states cannot tell. The sound IDs are in `reports/behaviour.json`.
- The kernel knows who caused a change, so it leaves that client out where vanilla does.
- A sound that the player makes is its own effect (`PlayerSound`), played from where they stand, in the players category.
- A provider gives a random pitch as a range, and the kernel rolls it once at the end of the tick.
- Item and mob sounds use the same cues.

## Consequences

A sound can arrive up to one tick later than in vanilla.
