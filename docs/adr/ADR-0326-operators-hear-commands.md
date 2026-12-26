# ADR-0326. A built-in command says whether it changed something

## Context

Vanilla tells the other operators what a command did only when it changed something, and names the console and RCON apart, with a setting for each.

## Decision

A built-in command ends with `success` when it changed something, `answer` when it only asked, and `reply` when it failed. `success` also tells the operators. `success` and `answer` are hidden from a player while `send_command_feedback` is off. RCON is its own recorded input, `Input::Rcon`, so a replay tells the same operators.
