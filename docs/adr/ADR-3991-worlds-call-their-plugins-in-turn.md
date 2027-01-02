# ADR-3991. Worlds on the workers call their plugins in turn

## Context

A plugin is one instance for all worlds ([ADR-0595](ADR-0595-plugins-run-on-the-whole-instance.md)), and what it keeps in its memory depends on the order of its calls. [ADR-0588](ADR-0588-split-the-state-by-world.md) keeps a world with claimed blocks on the tick thread for that reason. With a plugin that claims common blocks, that is every world. Only few steps call a plugin, but they are the ones that take nearly all the time, so moving those steps back to the tick thread would leave nothing to share.

## Decision

A world with claimed blocks runs its steps on the workers like any other, in the rounds of [ADR-3982](ADR-3982-a-world-runs-until-plugins-must-hear-it.md). Its part calls the plugin from the worker, as every call is a message to the plugin's thread ([ADR-0790](ADR-0790-plugins-run-on-threads-with-inboxes.md)).

- The calls of a round go in the order of the worlds. The first call of a part waits until every world before it has ended its round. From then on, the part makes its calls without waiting until its own round ends. This holds for all plugins together, not for each.
- The workers take the parts in the order of the worlds, and a worker that waits inside a part never starts another part. So the world that others wait for always runs.
- The wait for the turn is not part of the call: the hard deadline counts from the post. A part that ends in any way, a panic included, passes the turn on.
- A call lends the blocks of its own world only, and publishes the tables of its own world only. What the plugin queues, for any world, is applied when the round ends.
- A hook that runs beside the tick ([ADR-0651](ADR-0651-block-hooks-post-their-changes-at-the-end.md)) is no call in this sense: it takes no turn, and its world does not stop. Its starts wait in a list of the world, and the tick thread posts them in the order of the worlds when the round ends.

A plugin gets no copy for each world or worker, and promises nothing about its memory. This replaces the rule of ADR-0588 that a world whose blocks a plugin claims runs on the tick thread.

## Consequences

- The order in which a plugin is called, and so its state and a recording, does not depend on the number of workers.
- The calls into plugins take as long as with one worker. What runs at the same time is the rest of the steps. Hooks that run beside the tick are what takes the plugins' own time out of it.
- A world that calls no plugin in a round can hold up a later one that does, until its steps are done.
- Of another world, a plugin sees what was published last, which can be from before the round.
- While a part waits for its turn, its worker does nothing.
