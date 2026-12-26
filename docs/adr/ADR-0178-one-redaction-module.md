# ADR-0178. One redaction module

## Context

Reports and logs must hold no secrets and no player IP addresses. Addresses reach the log from the edge and from plugins, and are in replay recordings.

## Decision

- `orewyn::instance::redact` is the only code that removes secrets and addresses.
- The binary writes its whole log through it, so no call site has to remember.
- Free text loses every protected secret (such as the RCON password and plugin settings with a secret-like name) and every IPv4 and IPv6 address except loopback and unspecified ones.
- A config in a report also loses every plugin setting, whatever its name, and the user, password and query of URLs.
- A replay in a report has player addresses set to `0.0.0.0`; the digests stay, so it still replays unless a plugin's output depends on an address.
- There is no option to log player addresses.

## Consequences

The admin cannot see a player's or an RCON client's address in the log. A secret under an unusual name that a plugin itself logs is not caught. A four-part number that is not an address is hidden. The recording that `replay.record` writes on the instance's own disk is not redacted: it is what the admin asked for.
