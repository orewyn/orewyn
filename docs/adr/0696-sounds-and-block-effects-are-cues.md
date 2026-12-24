# 0696. Sounds and block effects are cues of a tick

Status: accepted

## Context

Players hear and see what others do to blocks. Vanilla calls `playSound`, `levelEvent` and `blockEvent` from the code of each block, and leaves out the client that has played an effect by itself. In orewyn a block provider only returns states, and the kernel applies them.

## Decision

The kernel keeps a list of cues beside the changed blocks of each world, and sends them after the blocks at the end of the tick, to the players within vanilla's range. A block provider says what a change sounds like (`place_sound`, `change_effect`, `break_effect`, `lid`), and adds to its `Reaction` the effects that the states cannot tell, such as an eye of ender. The sound IDs come from vanilla's own classes, in `reports/behaviour.json`. The kernel knows who caused a change, so it leaves that client out where vanilla does. A sound that the player makes, such as a bucket that fills, is its own effect (`PlayerSound`): the kernel plays it from where they stand, in the players category. A provider gives a random pitch as a range, and the kernel rolls it once at the end of the tick, because most hooks have no random source.

## Consequences

Plugin block providers do not set effects yet, and keep the defaults: a broken block shows, and nothing else sounds. Item and mob sounds use the same cues. A sound can arrive up to one tick later than in vanilla.
