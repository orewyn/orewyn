# ADR-3338. A short part ends a file of the vanilla data

## Context

A plugin may read thousands of small files of the vanilla data at its start. Each took two calls of the host, the second to learn that nothing was left, and the host resolved every folder of the path from the root of the disk ([ADR-0557](ADR-0557-plugins-read-the-vanilla-data.md)).

## Decision

`host:vanilla-data/files.read` answers with fewer than 1 MiB only when the answer reaches the end of the file, and the SDK stops there. The host looks for links only in the parts of a path below the data folder, and resolves the whole path when it finds one or the path is spelled another way. It answers a kept file that is asked for by its resolved path without looking at the disk.

## Consequences

Every host of this contract must fill each part. A change to a file that the host keeps, or its removal, is not seen until the instance starts again, as for its bytes before. A link above the data folder that changes while the instance runs is not seen either.
