# ADR-3731. Plugins show a hurt tilt and a totem animation without a hit or a save

## Context

The client saw the hurt tilt only with real damage and the totem animation only with a real save ([ADR-3379](ADR-3379-plugins-save-the-dying.md)). A minigame wants either picture for a reward or an explosion nearby.

## Decision

- `host:display/write` has `hurt-tilt` and `totem`, each for one player. They send packets and change no state: no damage event, no advancement of a used totem.
- The direction of a tilt is in degrees clockwise from where the player looks, as a yaw turns, so a plugin gets it from two yaws. The edge turns it into the client's own angle.
- `totem` shows the item in the held slot as a save does, and fails for an unknown item.

## Consequences

- Others see nothing. A plugin that wants them to hear it plays a sound.
- The tilt comes without the red flash and the hurt sound.
