# ADR-0620. The session client follows no redirect

## Context

The session check trusts what the services answer. A redirect can take the verify request, with the player's name and the server ID, from `https` to `http` or to a host that the discovery document does not name.

## Decision

The client of the session and profile services follows no redirect. A redirect is a failed request: the login is refused and the discovery document is read again. We do not check each hop instead: the discovery document already says where the endpoints are.

## Consequences

A service behind a redirect does not work: `services-discovery-url` and the endpoints of its document must name the final address.
