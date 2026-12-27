# ADR-0663. A plugin that keeps trapping is paused, not turned off

## Context

A trapping plugin must not spin, but turning it off ends a part of the game without a word to the players and takes away what the plugin made. This replaces the decision of [ADR-0033](ADR-0033-trap-counting-across-copies.md) and the rule of [ADR-0592](ADR-0592-a-critical-plugin-is-never-stopped.md) for plugins that are not critical.

## Decision

- A trap ends that copy only, and the host starts a new one at once.
- The `plugin-limits.traps-before-pause`th trap within a minute pauses the plugin for 1 second. Each further trap doubles the pause, up to 30 seconds. After 10 minutes without a trap the count starts again. A reload of the plugin starts it again too.
- A paused plugin keeps everything that it made: entities, NPCs, timers, chunk tickets, placeholders, commands. It gets no call. Its messages and the events that it reacts to wait, at most 1024 of each; what comes after that is left out. It decides nothing, and calls to its contracts answer that it is unavailable. Plugins that require it stay on.
- Every pause logs an error with the target `orewyn::alert`, and the status names the plugin and how long the pause lasts.
- A critical plugin is never paused, and one that becomes critical during its pause runs again at once.
- Only the admin turns a plugin off.

## Consequences

A plugin that protects something protects nothing while it is paused. A plugin with a bug that traps on every call costs one new copy every 30 seconds for as long as the instance runs.
