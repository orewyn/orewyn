# ADR-0498. The link speaks every version back to the last release

## Context

A rolling upgrade ([ADR-0303](ADR-0303-a-rolling-upgrade-goes-service-games-proxies.md)) needs the last release and the current one to link, however many link messages lie between them. One version step for each release is rejected: two builds of main could state one version and not understand each other.

## Decision

- Each change to the link messages takes the next version and is sent only on a link that has it.
- A build states the oldest version it still speaks, `OLDEST`, beside `VERSION`. It is never above the `VERSION` of the last release. A pre-release does not count as a release.
- Both ends of the range are in the handshake (format 2). The link uses the lower of the two current versions if both sides still speak it. Otherwise both refuse, and the error names both ranges.
- `cargo xtask check` compares `OLDEST` with the tag of the last release. Until there is a release, `OLDEST` is one below `VERSION` or older.
- Raising `OLDEST` is optional. After a release it may go up to that release's `VERSION`, and the encodings and version gates below it go in the same change.
- A patch release changes no link message.

## Consequences

- An upgrade that skips a release may be refused: upgrade through each release, or stop the whole cluster.
- The rolling upgrade test starts from `OLDEST`. No check sees a changed encoding that did not take a new version.
