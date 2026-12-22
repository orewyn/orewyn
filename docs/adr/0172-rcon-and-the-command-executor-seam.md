# 0172. RCON and the command executor seam

Status: accepted

## Context

0.7.0 needs RCON with the vanilla protocol. The command tree of 0.2.4, which it should send commands to, is built in parallel and is not on `main`.

## Decision

- RCON calls a trait, `CommandExecutor`, with one method from a command line to the answer text. The command tree implements it later.
- Until then `BuiltinCommands` has `help`, `list` and `stop`. No parser framework.
- `stop` cancels a token that the owner of the instance waits for, and the normal graceful shutdown runs.
- RCON is off by default, binds to `127.0.0.1`, and does not start without a password.
- A wrong password, or a command before a password, answers with ID -1 and closes the connection. Five failures from one address refuse it for five minutes. Passwords are compared in constant time for their length.
- A request holds at most 4096 bytes of text, checked before memory is reserved; answers are split into packets of that size. At most 16 connections; 10 seconds for the password; 30 idle minutes afterwards.

## Consequences

Vanilla RCON tools work. The protocol is not encrypted, so it is for localhost or a tunnel. Sixteen connections that wait without a password hold all slots for up to 10 seconds. `stop` over RCON has no permission levels: whoever has the password can use every command.
