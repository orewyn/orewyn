# 0691. An RCON password has at least 8 characters

Status: accepted

## Context

The [security standards](../design/security.md) ask for a minimum length of the RCON password from the operations milestone. RCON took any password that was not empty. Vanilla takes any.

## Decision

An instance with RCON enabled and a password of fewer than 8 characters does not start. The message names the key and the minimum.

## Consequences

Guessing is slower, together with the limit of five failures ([ADR 0252](0252-rcon-runs-the-command-registry.md)). An admin with a shorter password must change it before the instance starts.
