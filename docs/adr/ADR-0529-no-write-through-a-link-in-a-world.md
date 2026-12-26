# ADR-0529. No write goes through a link in a world

## Context

A world archive from elsewhere can hold a symbolic link at a name that orewyn writes, and a save would overwrite its target.

## Decision

A writer of a world folder removes what is at its temporary name and creates the file new. A file written in place, a region file or `session.lock`, is not opened when it is a link. A linked folder is followed.

## Consequences

- An admin cannot link a single region file or `session.lock` elsewhere.
- The check before the open stops a link that came with a world, not one that another process plants while the instance runs.
- A linked folder inside a world still leads writes out of it.
