# ADR-3938. A vehicle leaves with its only player

## Context

A player who left while riding joined again on foot where they sat, and the vehicle stayed in the world. Vanilla saves the vehicle of a player in the player file, as `RootVehicle`, when no other player is on it ([ADR-3719](ADR-3719-riders-are-saved-with-their-vehicle.md) left players out).

## Decision

- The player file keeps `RootVehicle` as vanilla writes it. One player's boat, minecart or mob vehicle, with its other riders, leaves the world when the player leaves.
- A chunk save leaves such a vehicle out, and saves its player at the same time, so that a crash finds the vehicle in one of the two files.
- A join loads the chunk of the vehicle before it returns, adds the vehicle and seats the player.
- A vehicle that a plugin owns stays in the world, and so does anything that is not a boat, a minecart or a mob. Vanilla has no other vehicle.

## Consequences

Others no longer see the boat or horse of a player who is offline. A join that puts a vehicle back can wait for one chunk. A crash between a dismount and the next save of the player can leave a boat or minecart twice.
