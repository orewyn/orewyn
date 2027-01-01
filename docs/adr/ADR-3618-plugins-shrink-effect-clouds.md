# ADR-3618. Plugins read area effect clouds and set their radius

## Context

What a glass bottle does to dragon breath is vanilla behaviour, which Fallow owns. No call read or changed a cloud, which the core runs.

## Decision

`host:entities/read.clouds` answers the clouds within a radius of a point, and `host:entities/write.set-cloud-radius` sets the radius of one by its UUID. A radius below 0.5 takes the cloud away, as the cloud's own ticks do, so that one call both shrinks and ends a cloud.

## Consequences

A plugin reads clouds as the last tick left them, and a change applies at the end of the tick. Two plugins that shrink one cloud in the same tick do not add up: the last radius wins. Effects, colour and duration stay the core's.
