# i0420. A command says whether it changed something

Status: accepted

## Context

Vanilla tells the other operators what a command did, but only when it changed something, and names the console and RCON apart, with a setting for each. The kernel had one `reply` for answers and failures, and took standard input and RCON as the same input.

## Decision

A built-in command ends with `success` when it changed something, `answer` when it only asked, and `reply` when it failed. The first also tells the operators; the first two are hidden from a player while `send_command_feedback` is off. RCON is its own recorded input, `Input::Rcon`, so a replay tells the same operators.

## Consequences

A new command chooses one of the three. Recordings made before this load as they did, with their RCON lines counted as the console's.
