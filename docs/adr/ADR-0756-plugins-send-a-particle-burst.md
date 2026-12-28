# ADR-0756. Plugins send a particle as one packet, as `/particle` does

## Context

`/particle` ([fallow#219](https://github.com/orewyn/fallow/issues/219)) sends one packet with a particle's options, a spread, a speed, a count and the force mode. Plugins had `particle`, which takes no options, speed or force, and `particles` ([ADR-0205](ADR-0205-particle-batches.md)), which sends one packet for each dot.

## Decision

`host:display/write` gets `particle-burst`, and the SDK `ctx.particle_burst`. The kind of particle uses the wire form of `particles`, with one kind and no dot, so there is one encoder, one parser and one check of block states. Speed is finite and not negative, as the command takes it. Force sets the packet's limiter override and not `always_show`, as vanilla's command does. The count is at most 16384, the most a client keeps of one layer.

orewyn does not choose viewers: the call goes to the player it names, and the plugin decides who sees it.

## Consequences

A count above 16384, which vanilla's command takes, is refused. The old `particle` call stays, so built plugins still load.

Security ([standards](../design/security.md)): the input is a plugin's. The bytes go through the bounded batch parser, the numbers must be finite, the count is capped, and a block state that does not exist is refused. The call needs `host:display/write`, adds no listener, file or config key, and is queued and dropped like the other particle commands.
