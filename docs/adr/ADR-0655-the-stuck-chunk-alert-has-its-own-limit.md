# ADR-0655. The alert of a stuck chunk has a limit of its own

## Context

[ADR-0636](ADR-0636-limit-plugin-text-in-instance-lines.md) leaves out a line with a plugin's error once the plugin has 100 of them in 10 seconds. The alert that a chunk keeps failing carries such an error, so the warnings of the same generator used up its limit and the operator got no alert.

## Decision

The alert counts in a window of its own: 100 alerts of one plugin in 10 seconds. The warning of each failed step stays in the window of the plugin's errors.

## Consequences

A generator that traps on many chunks still tells the operator. It can write up to 100 more lines with its text in 10 seconds. The other alerts are unchanged.
