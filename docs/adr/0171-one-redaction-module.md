# 0171. One redaction module

Status: accepted

## Context

Reports and logs must hold no secrets and no player IP addresses. Player addresses reach the log from the edge and can reach it from any plugin, and they are in replay recordings.

## Decision

- `loam_server::redact` is the only code that removes secrets and addresses.
- The binary writes its whole log through it, so no call site has to remember.
- Free text loses every protected secret (the RCON password and plugin settings with a secret-like name) and every IPv4 and IPv6 address except loopback and unspecified ones, which name this machine.
- A config in a report also loses every plugin setting, whatever its name, and the user, password and query of URLs.
- A replay in a report has player addresses set to `0.0.0.0`; the digests stay, so it still replays unless a plugin's output depends on an address.
- There is no option yet to log player addresses.

## Consequences

The admin cannot see a player's or an RCON client's address in the log. A secret under an unusual name that a plugin itself logs is not caught. A four-part number that is not an address is hidden. The recording that `replay.record` writes on the instance's own disk is not redacted: it is what the admin asked for.
