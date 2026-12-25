# 0134. The harness files observations by server tick

Status: accepted

## Context

A scenario step is three server ticks. The harness filed each observation under the step it had reached when a simulated client read the packet, and started step 1 a fixed time after it saw the players join. Both depend on the wall clock. On a loaded machine the same plugin gave "step 6" in one run and "step 7" in another, so the template and skill example tests failed now and then. A reload had the same flaw: the harness rewrote the package and went on, so the swap came at any later tick, or after the run had ended, and the comparison passed without a reload. A rolled back reload passed too.

## Decision

The kernel has controls that nothing uses unless a harness asks (`KernelStats::pace`):

- A mark at the end of every tick: each player in play gets `PlayerCommand::TickEnd`, which the edge sends as the `minecraft:ping` packet. It is on the same queue as every other command, so what a client reads after mark N belongs to a later tick.
- A hold between two ticks: the harness logs the players in, holds the loop at a multiple of 20 ticks, lets the players reach play one by one and releases it. The kernel takes them all in the next tick, and their joins end then: a client gets nothing of the world before.
- A gate on a tick: the loop does not run the first tick of the reload step before it has applied a reload set, and reports the outcome.

The harness derives steps from ticks only (`orewyn-sdk-test`, `clock.rs`).

## Consequences

A block observation is filed under the step that the scenario scripts it at, which the command carries to the player: a player that gets to it late no longer files it under a later step. An observation's step no longer depends on the machine's speed, and `reload_at` always reloads at the same tick or fails. An action that a scenario sends at a step still travels over the socket in real time: it takes effect in the first tick of the step on an idle machine and can be one or two ticks later on a loaded one. A plugin that acts every N ticks has the same phase in every run only if N divides 20.

The instance has a test control that production does not use. The other ways, guessing from arrival times or matching client packets with the replay recording, stay timing-dependent or are fragile.

A tick mark is a play ping with an ID below `i32::MIN / 2` (`orewyn::model::tick_mark`). Pings that plugins send with `host:clients` use the same packet, so the harness records a ping as an observation unless its ID is in that range.
