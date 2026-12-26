# ADR-0305. The resource pack of an instance

## Context

Vanilla offers every player one resource pack, accepts any URL with or without a hash, and waits for the client without a limit. Every wait on a peer needs a limit.

## Decision

- The keys are the table `[join.resource-pack]`: `url`, `sha1`, `id`, `prompt`, `required` and `timeout-ms`. An empty `url`, the default, offers nothing.
- A URL must be `https` and must come with the SHA-1 of the file, and the instance does not start otherwise. Without a hash the client cannot tell that it got the file the admin meant.
- `id` defaults to `UUID.nameUUIDFromBytes` of the URL, as vanilla does, so a client's cached answer is the same for both.
- `prompt` is plain text, not a JSON text component.
- The pack is pushed in configuration after the code of conduct, and the player waits there until the client reports an end: loaded, declined or failed. A player who declines a required pack is disconnected with vanilla's message; every other end lets them in.
- The wait has its own limit, `timeout-ms` (5 minutes), does not count against `pre-play-timeout-ms`, and shares its keep-alives and packet budget with the wait for the code of conduct. Bans and the whitelist are checked again after it.
- The instance never downloads the file.

## Consequences

- A player who is downloading holds a place of `max-players` for up to the limit, so clients that only answer keep-alives can hold places longer than `pre-play-timeout-ms`, within the limits on connections and logins for each address.
- `required` is the client's promise: a modified client can say that it loaded a pack that it did not.
