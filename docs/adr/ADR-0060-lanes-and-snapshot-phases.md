# ADR-0060. Run plugin calls in lanes and apply their writes after the phase

## Context

Plugin calls change shared state, so calls in any order would make results depend on timing.

## Decision

- A phase is a list of jobs, one for each plugin with work. Plugins that can reach each other through contracts form one lane. Jobs in a lane run one after another in plugin-ID order on one thread; the pool runs lanes in any order.
- A job reads a snapshot. Its writes and commands come back as a result, and the host applies the results in slot order after the phase.
- Handles are allocated at join and at world load, never during a phase.
- Apply runs on the tick thread.

## Consequences

No plugin is called while another thread runs it, and results are the same on any number of workers. A provider that many plugins call shares their lane.
