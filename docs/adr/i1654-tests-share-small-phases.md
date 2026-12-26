# i1654. A test shares small phases with the workers

Status: accepted

## Context

What mobs do must not depend on the number of workers (#1654), and the worlds of a tick are about to run side by side (#1517). `Pool::map_paced` keeps a phase on the tick thread while it is too small to be worth sharing, so a test with a few mobs never uses the workers. A test with enough mobs to use them (about 800) is too slow. And work that small, once shared, is often done by one worker before another wakes, so it finishes in order and a wrong order goes unseen.

## Decision

`RegionSettings::share_small_phases` sends every paced phase to the pool. No config key sets it, so only a program that builds the settings can. With it, each unit of a phase first pauses, every third one longer, so that the workers take the work and finish it out of order. It is not part of the config digest of a recording: it changes no result.

The test records an instance with mobs in two worlds and replays the recording with other numbers of workers. Every tick must have the same digest.

## Consequences

A change that lets the order of completion reach a result fails the test. The test cannot prove that no such order exists: an order shows only in a tick where two mobs do something whose order a client can see. The pauses make a test instance slower by a few milliseconds in each tick. A new phase on the pool is covered if it uses `map_paced`; a phase on `Pool::map` shares without the setting, but finishes in order when it is small.
