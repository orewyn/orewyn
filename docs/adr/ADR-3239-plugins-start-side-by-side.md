# ADR-3239. Plugins start side by side

## Context

Plugins started one by one, so a start took as long as all of them together. A plugin's `init` and `start` can call the contracts that its manifest declares, and both can ask the host to change things.

## Decision

- Each plugin starts on a thread of its own, at most `plugins.threads` at a time.
- Two plugins that can reach a common plugin through `requires` and `optional`, directly or through others, start one after another, in plugin-ID order. So do two that may use the shared database. A start sees what it saw when the plugins started one by one.
- Other plugins start at the same time. What they ask of the worlds is already applied in plugin-ID order, whatever thread asked first.
- Their log lines are kept back and written in plugin-ID order. So are the lines of the instance about one plugin's start.

## Consequences

- A slow plugin holds back the log lines of the plugins after it, not their starts. A line carries the time at which it is written, and not the span in which the plugin wrote it.
- Limits that all plugins share, such as the number of worlds, go to whichever asks first when they run out during a start.
- A start takes as long as the slowest chain of plugins that wait for one another.
- A reload still starts its plugins one by one.
