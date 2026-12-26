# ADR-0629. A plugin's text in the instance's log lines is cut and limited

## Context

[ADR-0306](ADR-0306-limits-the-review-left-open.md) limits the lines that a plugin logs itself. The instance also writes a plugin's text in lines of its own: the error of a call that failed, and what a command says that it changed or answers to the console. A plugin without `host:log/write` could fill the log with them.

## Decision

Such text is cut at 4 KiB, as a plugin's own line is. Each plugin also has a number of these lines in a window of 10 seconds: 100 with its errors and 1,000 with what its commands say. The two have windows of their own, apart from those of its log levels. The first line that is left out is told once in the window as a warning. A line that cannot repeat without limit, such as a failed start or reload, is only cut.

## Consequences

A plugin that fails in every tick shows its first 100 errors of each 10 seconds. The traps are still counted, and a plugin is still disabled after `traps-before-disable`. A burst of more than 1,000 command reports loses the log lines over the limit, also those of the admin command log. Chat, console and RCON answers are not changed. Other strings that a plugin passes to a host call and that a refusal repeats are not covered.
