# ADR-0760. Plugins read and set the weather timers

## Context

A plugin that runs the weather must keep its remaining time over a restart and take the duration of `/weather`. `host:worlds` gave it only the kind of weather, and `set-weather` writes one time to every timer.

## Decision

- `host:worlds/read.weather-timers` gives the five values of `weather.dat`, and `host:worlds/manage.set-weather-timers` writes them. The SDK type is the `Weather` of the chunk model, so a plugin counts it down as vanilla does.
- The kernel keeps and saves them as it keeps its own. A plugin needs no storage of its own for the weather.
- The settings that `read` gives are published before `settings-changed` is raised, so a plugin reads the duration of `/weather` in the handler of the event.
- `set-weather-timers` raises `orewyn:world/settings-changed` only when `raining` or `thundering` changes. A timer that a plugin counts down is time that passes, which [ADR-0367](ADR-0367-plugins-set-the-settings-of-a-world.md) does not tell.

## Consequences

A plugin that writes back the timers every tick raises no event for it. `/weather` still raises the event each time, and the plugin then reads the duration that it set. A plugin that only reads the timers does not hear of another plugin writing a new time.
