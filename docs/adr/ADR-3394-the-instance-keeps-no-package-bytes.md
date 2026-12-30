# ADR-3394. The instance keeps no package bytes

## Context

A plugin package is several MiB, and the instance needs its bytes only to compile it. A reload reads the plugin directory again.

## Decision

After the start and after each reload, the instance keeps the digest and the manifests of each package. A reload set that starts a new copy of an unchanged package reads the file again and checks the digest. A replay keeps the bytes that its recording holds. All holders of a manifest share one.

## Consequences

A plugin that is in use and whose package file is gone cannot start a new copy from a reload: a changed `raise-limits` waits for the next start for it. A set that would turn on another plugin of that file is refused.
