# Operations guide

How to watch, control and diagnose one instance. All network tools are off by default and, when on, listen on `127.0.0.1`. The keys are in the [config reference](../reference/config.md).

## Console

The terminal that runs the instance is a console at operator level 4. It takes the [commands](commands.md), with or without the `/`.

- Tab completes command names, fixed words and player names, as far as the client's Tab does. Commands that plugins add need a player, so the console neither offers nor runs them.
- Up and Down bring back earlier lines. The history lasts until the instance stops and is never written to disk.
- The log prints above the prompt.
- Ctrl-C stops the instance. Ctrl-D ends the console and the instance runs on.

When standard input or output is a pipe or a file, or the terminal cannot be drawn on (`TERM=dumb`), each line of standard input is a command, without history or completion.

## Metrics

```toml
[metrics]
enabled = true
# bind = "127.0.0.1"
# port = 9225
```

`curl http://127.0.0.1:9225/metrics` gives the [metrics](../reference/metrics.md) in the Prometheus text format. A Prometheus job needs only the target `127.0.0.1:9225`. The endpoint has no password: to scrape from another machine, use a tunnel or a proxy that checks who asks.

`--metrics-out <file>` writes the same source as one JSON line each second; the benchmark tool uses it. A build with `--features metrics` also counts packets, bytes and allocations.

## RCON

```toml
[rcon]
enabled = true
password = "a long random password"
# bind = "127.0.0.1"
# port = 25575
```

Any vanilla RCON client works, for example `mcrcon -H 127.0.0.1 -P 25575 -p <password> list`. It runs the [commands](commands.md) at operator level 4, as standard input does. Commands that plugins add need a player, so RCON cannot run them.

The password has at least 8 characters, or the instance does not start. Whoever has the password has every command, such as `op` and `stop`. RCON is not encrypted. Keep it on localhost, or reach it through an SSH tunnel. Five wrong passwords from one address refuse that address for five minutes. The config file holds the password: let only the instance's user read it.

## Query

```toml
[query]
enabled = true
# bind = "127.0.0.1"
# port = 0    # 0 is the port of the game
```

Server lists and monitoring tools read the instance with the vanilla [Query protocol](https://minecraft.wiki/w/Query) over UDP: the MOTD, the default world, the game port, the version, and the players online with their names. The plugin list is empty. It has no password: **anyone who can reach the port can ask.** To open it to other machines, set `bind = "0.0.0.0"` and open the UDP port in the firewall.

One address is answered at most 20 times a second, and a challenge token is good for 30 seconds or less ([ADR 0700](../adr/0700-the-query-listener.md)). The answer takes the MOTD from `motd`; what a plugin changes in the server list does not show here.

## HTTP of plugins

`[http]` is the listener that hands requests to plugins: [Serve HTTP](plugins.md#serve-http).

## Crash reports

A panic writes a text report to `crash-reports/` (`crash-report-dir`): the version, the panic and its backtrace, the plugins, and the config with secrets and plugin settings hidden. With `replay.record = true` or `--record`, a copy of the recording is next to it, with player addresses removed; [run it again](replay.md) to see the last ticks. Read a report before you send it: player names and UUIDs are in the replay.

A panic does not always end the process. If ticks stop, restart the instance.

## What is redacted

The log and crash reports show `<redacted>` for the RCON password and for plugin settings whose names look like secrets, and `<ip>` for every IP address except loopback and unspecified ones. The recording in `replay.path` is not redacted: treat it as private.
