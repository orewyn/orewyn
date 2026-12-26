# i1182. A forwarding secret has at least 12 bytes

Status: accepted

## Context

The [security standards](../design/security.md) ask for a minimum length of the forwarding secret. Any secret that was not empty was taken. An answer of the proxy is signed with the secret, so whoever captures one can guess a short secret offline and then log in as anyone. Velocity 4.4.1 generates a secret of 12 letters and digits.

## Decision

An instance or a proxy that uses forwarding does not start with a secret of fewer than 12 bytes, counted without the spaces and line ends around it. The message says where the secret came from and the minimum. The secret that Velocity generates passes.

## Consequences

An admin with a shorter secret must change it on the proxy and on every instance before they start. Only the length is checked: a secret of 12 bytes that is a common word can still be guessed.
