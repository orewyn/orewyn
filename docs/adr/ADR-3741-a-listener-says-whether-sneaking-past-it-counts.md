# ADR-3741. A listener says whether sneaking past it counts

## Context

The service for vibrations ([ADR-0694](ADR-0694-a-kernel-service-for-vibrations.md)) drops what a sneaking player makes, so only Orewyn can tell their advancements of `avoid_vibration`. Vanilla tells it for a sculk sensor, a calibrated one and a warden, and not for a shrieker or an allay, and a listener of a plugin does not say which of these it is.

## Decision

A listener is `avoidable` unless its plugin makes it with `Listener::unavoidable`. The kernel tells the advancements of a sneaking player of it when an avoidable listener in range has no vibration on its way, before it looks at wool, as vanilla does.

## Consequences

A plugin built before this keeps its bytes, and all its listeners count. A plugin with a shrieker or an allay must say so.
