# 0252. RCON runs the command registry

Status: accepted

## Context

The operations milestone needs RCON with the vanilla protocol. The command registry ([ADR 0206](0206-one-command-registry.md)) runs on the kernel thread and already takes the lines of standard input.

## Decision

- RCON sends each line to the kernel as a console line, the same input as standard input, with a channel for the answer. It runs at operator level 4, is recorded in replays and is answered at the next tick. A command that does not answer within 10 seconds gets a fixed text.
- What the command says to its sender is the answer, and also goes to the log.
- `stop` asks the owner of the instance to stop, and the normal graceful shutdown runs.
- RCON is off by default, binds to `127.0.0.1`, and does not start without a password.
- A wrong password, or a command before a password, answers with ID -1 and closes the connection. Five failures from one address refuse it for five minutes (not on loopback since [ADR i1429](i1429-loopback-is-never-locked-out.md)). Passwords are compared in constant time for their length.
- A request holds at most 4096 bytes of text, checked before memory is reserved; answers are split into packets of that size. At most 16 connections; 10 seconds for the password; 30 idle minutes afterwards.

## Consequences

Vanilla RCON tools work. The protocol is not encrypted, so it is for localhost or a tunnel. Sixteen connections that wait without a password hold all slots for up to 10 seconds. RCON has one level: whoever has the password can use every built-in command. A plugin command is an event of a player, so RCON cannot run it.
