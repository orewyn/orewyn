# ADR-0649. The tick takes back what a call in step holds

## Context

A call in step ends for the tick at the hard deadline ([ADR-0590](ADR-0590-plugin-threads-come-before-held-acts.md)), but the handler goes on. A use of a claimed block and a station question hold the chunks of a world meanwhile, and a handler that waits for its own change waits for the tick.

## Decision

- The blocks of a world are lent to a call in step through a cell that the tick and the thread of the plugin share. Each function of `host:blocks/level` locks it for its own length only. At the deadline the tick takes the blocks out, and every later function of that call fails. What the call set before stays, as after a trap.
- The blocks are lent when the turn of the call comes, not while it is in the inbox. Before that, the tick applies the block changes that the same plugin has posted for that world.
- Plugins that reach each other through contracts share a thread, so a call in step waits for the handler of any of them.
- A plugin can wait until a change is applied only in a call that the tick does not wait for. In a call in step, in a contract call made from one, in `init` and the state hooks, in a job and in a generator, the wait is refused with an error at once.
- When a call in step comes to a thread whose handler waits for a change, the wait ends at once with an error that says so. The change is still applied.
- When plugins run in step with the tick, in the harness, the tick applies what was posted as soon as every running handler has ended or waits, in the order of plugin IDs, and then lets the waiting ones go on.

## Consequences

- A call that times out can leave half of its blocks set.
- Until no call is in step any more, a handler has to expect that a wait ends early. `after-applied` ([ADR-0578](ADR-0578-plugins-read-a-published-view.md)) does not.
