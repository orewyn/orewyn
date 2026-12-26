# ADR-0336. Import the settings of a vanilla server

## Context

An admin who moves from the vanilla server would otherwise translate about 60 properties by hand.

## Decision

`orewyn import <folder>` writes a new config from `server.properties` and copies the four list files next to it.

- The config holds only what the properties say; every other key keeps its default.
- Each property that is not carried, or is carried with a change, is printed with the reason. A property with no value is not named.
- The three dimensions are three worlds with `vanilla:anvil` on the save of the vanilla server, which is not copied, because a world can be large.
- The import never opens a listener wider than orewyn's default: RCON and Query stay on localhost.
- The command writes nothing in the source folder and overwrites no file.

## Consequences

The instance saves into the vanilla world, so an admin who wants to keep it copies the folder first.
