# ADR-0033. Disable a plugin that keeps trapping

## Context

A trapping plugin must not be restarted forever.

## Decision

- A trap ends that copy only. The host starts a new one, which gets `init` and `start` again.
- At `plugin-limits.traps-before-disable` traps the host disables the plugin and its hard dependents, and the alert line names the plugin and the count.
- A plugin that a world uses is never disabled ([ADR-0592](ADR-0592-a-critical-plugin-is-never-stopped.md)).
