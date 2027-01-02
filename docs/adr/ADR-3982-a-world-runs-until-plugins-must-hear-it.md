# ADR-3982. A world runs its steps until plugins must act

## Context

[ADR-0588](ADR-0588-split-the-state-by-world.md) has each world run all its steps before the next world. Today plugins hear what a step raised before the next step starts, and what they answer changes that next step: a blow that a plugin watches lands only after the answer. Posting events once after all steps would land it many steps late, which a client can see.

## Decision

With several worlds, the steps from `push_carts` to `flight` run in rounds.

- In a round, each world runs its steps until one of them raised an event that a plugin hears, or called a plugin, or until it has run them all.
- After a round, on the tick thread and in the order of the worlds, the parts are joined, what was held for other worlds is applied, and the events are posted. Then the intake runs, which is a point of its own in a recording. The worlds that are not done go on with their next step.
- Whether a world stops follows from its own tables alone, never from what waits in a queue.
- A part holds one world. Workers take several parts each; a part never holds several worlds. Worlds that are too cheap to share run their parts on the tick thread, one after another.
- A step gives what it does to other worlds to a list of its world: messages to players elsewhere, the scoreboard, and what counts for the whole instance. It finds players of other worlds in a read-only list that is made before the steps.
- A step raises no event that no plugin hears.

With one world, the steps run on the whole state, and the post and the intake run after every step.

This replaces two rules of ADR-0588: that a part can hold several worlds, and that cheap worlds run on the whole state.

## Consequences

- Within a world, plugins act between the same two steps as before.
- A plugin that hears several worlds gets the events of a tick by round and then by world, not by step. What it changes in another world lands between two steps of that world that can differ from before.
- A client gets messages from other worlds after what its own world sent in the round.
- With several worlds, what clients do during the steps waits for the end of a round, not of a step.
- A world whose plugins act after every step gains nothing, and its rounds cost a split and a join each.
