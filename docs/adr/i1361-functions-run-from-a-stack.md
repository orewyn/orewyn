# i1361. Functions run from a stack of their own, checked against the commands of the instance

Status: accepted

## Context

Data packs hold functions that call each other, often themselves as a loop, thousands of calls deep. The commands of orewyn run when they are called and answer with text, not with a value, while `return` and `execute if function` need one.

## Decision

- The instance reads the function files and tags of every pack of the default world once, at the start. The kernel checks each line that is no macro with the command parser at level 2, on first use, and leaves a function with a bad line out, as vanilla does.
- A call pushes a frame onto a stack in the kernel; nothing calls a function on the program's stack but `execute if function` and `return run`, which nest at most 32 deep.
- One budget, `max_command_sequence_length` up to 1,048,576, bounds a call with all it calls, and all load and tick functions of one tick together. Vanilla gives each tick function its own; one budget bounds the tick whatever a pack holds.
- A command's value for `return run` is a count where it has one, else 1 or 0. `execute store` (#1360) needs the value of every command and builds on this.

## Consequences

A loop of any depth costs no stack. A new command works in functions without more code. `reload` (#1362) reads the files again and checks them anew. `function … with` waits for the data sources of `data` (#1351).
