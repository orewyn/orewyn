# ADR-0482. A forwarding secret has at least 12 bytes

## Context

An answer of the proxy is signed with the forwarding secret, so whoever captures one can guess a short secret offline and log in as anyone.

## Decision

An instance or proxy that uses forwarding does not start with a secret of fewer than 12 bytes, counted without surrounding spaces and line ends. The message says where the secret came from and the minimum. A secret that Velocity generates passes.

## Consequences

Only the length is checked: a common word of 12 bytes can still be guessed.
