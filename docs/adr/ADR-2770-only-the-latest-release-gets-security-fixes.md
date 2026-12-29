# ADR-2770. Only the latest release gets security fixes

## Context

A reporter and an admin must know which versions get a security fix. Orewyn supports only the latest Java Edition release, and each older line that gets fixes costs a backport and its own checks.

## Decision

A security fix goes into a new release, and only the latest release is supported. Before the first release, only the latest commit of `main` is supported. A flaw is reported through GitHub private vulnerability reporting. `hello@orewyn.com` is the contact for a reporter who cannot use GitHub.

## Consequences

An admin who stays on an older release gets no security fix without an upgrade.
