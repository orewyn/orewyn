# i1428. The config and log files are not for other users

Status: accepted

## Context

A generated `orewyn.toml` took the rights of the umask, and an admin later writes `rcon.password` and `management.secret` into it. The log files tell who plays. With the usual umask 022 every local user read them.

## Decision

On Unix, a config file that orewyn creates (at a start or by `orewyn import`) has mode 0600, and a log file that it creates has mode 0640. orewyn does not change the mode of a file that exists. A start warns when the "others" read bit is set on a file that holds a secret: the config file with `rcon.password`, `management.secret` or a database URL with a password in it, `forwarding.secret-file`, `management.secret-file` and `management.tls-key`. Group access gives no warning, since an admin can hand secrets to a group on purpose.

## Consequences

A tool that runs as another user must be in the group of the instance to read the logs, and needs a changed mode to read the config. Files from an earlier version keep their modes; the warning names those with a secret. Windows is not covered: a file takes the access list of its folder.
