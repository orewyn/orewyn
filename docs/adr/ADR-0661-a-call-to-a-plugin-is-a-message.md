# ADR-0661. A call to a plugin is a message with an answer, numbered in the plugin

## Context

A plugin gets a thread of its own ([ADR-0590](ADR-0590-plugin-threads-come-before-held-acts.md)), so the kernel needs one way into it that can become an inbox. A change that a plugin queues has to say which call asked for it.

## Decision

- Every call that the kernel makes to a plugin is one message, and every answer one message. The plugin's slot sends them, and nothing else reaches its instance. A native plugin still implements the `PluginInstance` trait: one function turns each message into its method.
- The mobs of a plugin are asked through its contract, with the same messages.
- Each kind of message says whether it is a call in step. A command of a plugin that runs inside another is a kind of its own.
- The plugin's cell gives each call into the plugin the next number, so the calls of the kernel and of contracts share one count. A queued change carries it. `init`, `start` and the calls of spare copies have the number 0.

## Consequences

- The sender of a call does not learn its number.
- A plugin that a reload restarts counts from the start again.
