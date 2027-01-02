# ADR-3750. systemd reads the state of the health checks

## Context

A unit of `Type=simple` starts the units after it before the instance takes players, and restarts only a process that ends. The [health checks](ADR-3749-health-checks-have-a-listener-of-their-own.md) already know whether an instance is alive and ready.

## Decision

With `NOTIFY_SOCKET` set, the instance speaks `sd_notify` itself, in the standard library, on the thread of the health listener, which then runs with `health.enabled` off too. `READY=1` and `STATUS=` follow `/ready`, and `WATCHDOG=1`, twice in each `WATCHDOG_USEC`, follows `/live` with its limit `health.hung-after-ms`.

While a started instance is not ready yet, such as a proxy with no game instance, it asks for more start time every second. From the moment a stop begins it asks for more stop time, for 30 minutes at most.

## Consequences

A unit ordered after a proxy starts only once a game instance is linked, so a game instance must not be ordered after its proxy. systemd ends a hung instance only after `health.hung-after-ms` and then `WatchdogSec`. A save that hangs is killed after 30 minutes and the stop timeout of the unit, and not before: the kernel does not tell yet whether a save still makes progress.
