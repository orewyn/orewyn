# ADR-3680. A plugin's player-name argument takes selectors, and access reads give an address

## Context

Vanilla's `/op`, `/ban` and `/whitelist` name players by name or selector, online or not, and `/ban-ip` names the address of an online player. A plugin could do neither, so Fallow could not provide these commands.

## Decision

`offline_player` takes a selector, as vanilla's game profile argument does. The instance gives the plugin a list of profiles. A method takes all of them as `&[Profile]` or `Vec<Profile>`, or one as `Profile`. `host:access/read` gets `address`, the address of an online player by name.

## Consequences

A selector of several players for a `Profile` parameter fails with "Only one player is allowed". `Arg::Profile` is now `Arg::Profiles`, and a plugin built against the old contract is rebuilt. An address is as private as the ban lists, so it needs the same permission.
