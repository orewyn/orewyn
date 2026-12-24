# i0289. The resource pack of an instance

Status: accepted

## Context

Vanilla offers every player one resource pack, named in `server.properties` ([issue 289](https://github.com/orewyn/orewyn/issues/289)). It accepts any URL, with or without a hash, and waits for the client without a limit of its own. [security.md](../design/security.md) asks for an `https` URL with a hash, and for a time limit on every wait on a peer. Packs for one player or world are a plugin's matter ([issue 442](https://github.com/orewyn/orewyn/issues/442)).

## Decision

- The keys are the table `[join.resource-pack]`: `url`, `sha1`, `id`, `prompt`, `required` and `timeout-ms`. An empty `url`, the default, offers nothing.
- A URL must be `https` and must come with the SHA-1 of the file, and the instance does not start otherwise. Vanilla only warns about a missing hash; without one the client cannot tell that it got the file the admin meant.
- `id` defaults to `UUID.nameUUIDFromBytes` of the URL, as vanilla does, so a client's cached answer is the same for both.
- `prompt` is plain text. Vanilla reads a JSON text component.
- The pack is pushed in configuration after the code of conduct, as vanilla orders them, and the player waits there until the client reports an end: loaded, declined or failed. A player who declines a required pack is disconnected with vanilla's message; every other end lets them in, as vanilla does.
- The wait has its own limit, `timeout-ms` (5 minutes), does not count against `pre-play-timeout-ms`, and shares its keep-alives and packet budget with the wait for the code of conduct (`edge/states/wait.rs`). Bans and the whitelist are checked again after it.
- The instance never downloads the file.

## Consequences

- An admin who serves a pack over `http` or without a hash has to change that before moving to orewyn.
- As with the code of conduct, a player who is downloading holds a place of `max-players` for up to the limit, so clients that only answer keep-alives can hold places longer than `pre-play-timeout-ms`, within the limits on connections and logins for each address.
- `required` is the client's promise: a modified client can say that it loaded a pack that it did not.
