# ADR-0180. Crash reports

## Context

A crash report needs the version, the config without secrets, the plugin list and the replay when recording is on. A replay cannot be cut to its last ticks: each tick builds on all before it.

## Decision

- The binary installs a panic hook. It prints the redacted message instead of Rust's default one and writes `crash-report-dir/crash-<ms>-<pid>-<n>.txt`, readable by the instance's user only.
- When recording is on, a redacted copy of the whole recording lies next to the report. A recording over 256 MiB is not copied; the report names it.
- The recorder flushes whenever its queue is empty, so the file holds every finished tick. The tick that panicked is not in it.
- One process writes at most five reports.
- The hook does not stop the process: a panic in one connection's task stays that connection's failure. A stuck or panicked kernel thread ends it ([ADR-0330](ADR-0330-end-a-process-that-no-longer-ticks.md)).

## Consequences

Recording with many idle ticks makes one small write each tick.
