# 0051. The login and join events

Status: accepted

## Context

The event pipeline milestone needs host events that plugins can decide, and the status ping alone has no veto and no pipeline field.

## Decision

`orewyn:player/login` is raised after the session check and before login success. Its fields are `cancel` (Veto, fail closed) and `reason` (Value, fail open). A fail closed login check refuses logins when it times out or traps, and the reason says so. The edge waits at least 5 seconds for the kernel's answer before it refuses a login as busy, far longer than for a status ping, so a late tick does not refuse a player. Apply re-checks the player limit: with one free slot and two logins in a batch, the first in raise order joins. `orewyn:player/join` is raised when the player enters play and routes to the copy of the player's world. Its fields `tab-header` and `tab-footer` are Pipeline fields. Join has no Cancel. Plugins cannot change authentication.

## Consequences

A ban plugin is a few lines. A broken ban plugin blocks logins until the admin disables it, which is the safe failure.
