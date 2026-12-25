# i1254. The link speaks every version back to the last release

Status: accepted

Replaces the version rule of [ADR 0194](0194-link-framing-versions-and-backpressure.md): "its current version and the one before".

## Context

A [rolling upgrade](i0281-a-rolling-upgrade-goes-service-games-proxies.md) needs instances of the last release and of the current one to link. The link version goes up with each new kind of message, and a link accepts versions at most one apart. Two releases with two new kinds of message between them would refuse each other.

The other option was one version step for each release, shared by all its additions. Then two builds of main could state the same version and not understand each other, and whoever adds a message would have to know whether the last number was already released.

## Decision

- **Each change to the link messages keeps taking the next version**, and is sent only on a link that has it, as now.
- **A build states the oldest version it still speaks, `OLDEST`, beside `VERSION`.** It is never above the `VERSION` of the last release. A pre-release does not count as a release.
- **Both ends of the range are in the handshake**, which becomes format 2. The link uses the lower of the two current versions if both sides still speak it. Otherwise both sides refuse, and the error names both ranges.
- **`cargo xtask check` compares `OLDEST` with the tag of the last release.** Until there is a release, `OLDEST` is one below `VERSION`, or older.
- **Raising `OLDEST` is optional.** After a release it may go up to that release's `VERSION`, and the encodings and version gates below it go in the same change.
- **A patch release changes no link message.** Main may have given the next version to another message already.

[#1386](https://github.com/orewyn/orewyn/issues/1386) builds this. It comes before the first release, so no released build speaks handshake format 1.

## Consequences

- Any number of additions fit between two releases.
- Encodings and gates stay for up to a release longer than before.
- An upgrade that skips a release may be refused: upgrade through each release, or stop the whole cluster.
- The rolling upgrade test starts from `OLDEST`, so it covers every gate a real upgrade can meet. No check sees a changed encoding that did not take a new version.
- A cluster built from main before #1386 is stopped as a whole once to take it.
