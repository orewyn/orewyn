# ADR-0639. The plugin strings that the instance's log lines repeat are cut and limited

## Context

[ADR-0636](ADR-0636-limit-plugin-text-in-instance-lines.md) limits a plugin's errors and command text in the instance's lines. A plugin could still fill the log with names, IDs, paths and command lines that it passes to a host call and that the instance repeats.

## Decision

Such a line has the limits of ADR-0636: each string is cut at 4 KiB, and each plugin has a number of lines in a window of 10 seconds. Refusals and failures have a window of their own, with 100 lines. Reports, such as a loaded world or a chat line that a plugin wrote with `say`, count against the 1,000 lines of its command text.

The instance knows who asked from the plugin of each operation or command line that it applies. Work of the instance itself has no plugin: its strings are not limited, and only lines that also carry plugin strings, such as chat and world lines, are cut. A refused drop of an event counts against all plugins that decided the field, because a result does not say which of them added an element.

## Consequences

A plugin that runs `say` more than 1,000 times in 10 seconds loses the log lines over the limit. Players still receive the chat. A chat line of over 4 KiB is cut in the log.
