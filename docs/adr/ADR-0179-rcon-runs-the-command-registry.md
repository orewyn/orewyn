# ADR-0179. RCON runs the command registry

## Context

Admins use vanilla RCON tools, and the command registry ([ADR-0157](ADR-0157-one-command-registry.md)) already takes the lines of standard input.

## Decision

- RCON speaks the vanilla protocol and sends each line to the kernel as a console line, with a channel for the answer. It runs at operator level 4, is recorded in replays and is answered at the next tick. A command that does not answer within 10 seconds gets a fixed text.
- What the command says to its sender is the answer, and also goes to the log.
- `stop` asks the owner of the instance to stop, and the normal graceful shutdown runs.
- RCON is off by default, binds to `127.0.0.1`, and does not start without a password ([ADR-0248](ADR-0248-an-rcon-password-has-at-least-8-characters.md)).
- A wrong password, or a command before a password, answers with ID -1 and closes the connection. Five failures from one address refuse it for five minutes (loopback: [ADR-0536](ADR-0536-loopback-is-never-locked-out.md)). Passwords are compared in constant time for their length.
- A request holds at most 4096 bytes of text, checked before memory is reserved; answers are split into packets of that size. At most 16 connections ([ADR-0405](ADR-0405-one-address-has-a-share-of-the-rcon-places.md)); 10 seconds for the password; 30 idle minutes afterwards.

## Consequences

The protocol is not encrypted, so it is for localhost or a tunnel. RCON has one level: whoever has the password can use every built-in command.
