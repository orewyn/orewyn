# ADR-0535. The config and log files are not for other users

## Context

The config file can hold `rcon.password` and `management.secret`, and logs tell who plays.

## Decision

- On Unix, a config file that orewyn creates (at a start or by `orewyn import`) has mode 0600, and a log file that it creates has mode 0640. orewyn does not change the mode of an existing file.
- A start warns when the "others" read bit is set on a file that holds a secret: the config file with `rcon.password`, `management.secret` or a database URL with a password, `forwarding.secret-file`, `management.secret-file` and `management.tls-key`. Group access gives no warning.

## Consequences

A tool that runs as another user must be in the instance's group to read logs, and needs a changed mode to read the config. Windows is not covered.
