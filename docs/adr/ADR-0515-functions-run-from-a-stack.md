# ADR-0515. Functions run from a stack of their own, checked against the commands of the instance

## Context

Data pack functions call each other, thousands of calls deep. orewyn's commands run when called and answer with text, while `return` and `execute if function` need a value.

## Decision

- The instance reads the function files and tags of every pack of the default world once, at the start. The kernel checks each line that is no macro with the command parser at level 2, on first use, and leaves out a function with a bad line, as vanilla does.
- A call pushes a frame onto a stack in the kernel. Only `execute if function` and `return run` call a function on the program's stack, and they nest at most 32 deep.
- One budget, `max_command_sequence_length` up to 1,048,576, bounds a call with all it calls, and all load and tick functions of one tick together. Vanilla gives each tick function its own.
- A command's value for `return run` is its count where it has one, else 1 or 0.

## Consequences

`execute store` and `function … with` are not supported.
