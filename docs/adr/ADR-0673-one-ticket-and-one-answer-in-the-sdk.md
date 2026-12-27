# ADR-0673. One ticket and one answer in the SDK

## Context

[ADR-0671](ADR-0671-the-api-of-the-sdk-has-one-form-for-each-idea.md) gives every call whose answer comes later one `Ticket`, and every answer the form `Answer<T>` with a `result: Result<T, Error>`. Three answers did not fit that form. A cluster call failed with a `ClusterError` that says whether the provider can have run the call. A profile lookup failed with a `ProfileError` that told an unknown player from a service that did not answer. The answer of `Ctx::resolve` also holds the waiting command, which a plugin needs when the words fail too.

## Decision

- A failed cluster call is an `Error`. `Error::cluster` gives the `ClusterError`, which is `None` for every other error.
- A profile lookup that finds no player is `Ok(None)`. A service that does not answer is an `Error`, and `ProfileError` goes.
- `Resolved` holds an `Answer<Vec<Arg>>` in `answer`, next to `console`.
- `Ctx::resolve` makes its ticket in the SDK and sets the highest bit, so that it never equals a number of the host. The WIT contract does not change.

## Consequences

- One map from tickets can hold what waits for any service.
- A second kind of error with a reason of its own would need another method on `Error`.
