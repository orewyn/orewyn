# ADR-0611. One address has a share of the link handshakes

## Context

A link listener holds 16 connections that have not finished the handshake. One address that sends nothing must not hold all of them and keep every other instance from linking.

## Decision

One address holds at most 4 of the 16; an IPv6 `/64` counts as one address, as for logins. A connection over the share is closed at once. The share is a field of the link's limits, not a config key.

## Consequences

Filling the listener takes 4 addresses. Instances that reach a listener from one address, such as several on one host or behind one NAT, share 4 handshakes; one over that dials again after its backoff.
