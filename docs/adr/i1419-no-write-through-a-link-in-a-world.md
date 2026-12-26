# i1419. No write goes through a link in a world

Status: accepted

## Context

A world archive from somewhere else can hold a symbolic link at a name that orewyn writes, such as `level.dat_new`. The next save then overwrites the file that the link points at, as the instance's user. The [threat model](../design/security.md#threat-model) rules out a path outside its folder.

## Decision

A writer of a world folder removes what is at its temporary name and creates the file new. A file that is written in place, a region file or `session.lock`, is not opened when it is a link. A linked folder is still followed.

## Consequences

An admin who linked a single region file or `session.lock` elsewhere must put the file back. The check before the open is a second step, which stops a link that came with a world, not one that another process plants while the instance runs. A linked folder inside a world still leads writes out of it.
