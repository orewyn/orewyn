# ADR-0248. An RCON password has at least 8 characters

## Context

A short RCON password is easy to guess.

## Decision

An instance with RCON enabled and a password of fewer than 8 characters does not start. The message names the key and the minimum.

## Consequences

This is stricter than vanilla, which takes any password.
