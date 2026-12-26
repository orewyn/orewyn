# ADR-0006. The connection is a typestate state machine

## Context

A packet that is valid in one state is invalid in another, and a mutable enum lets code handle a packet in the wrong state by mistake.

## Decision

Each connection state is its own type: handshake, status, login, configuration and play. A state consumes itself and returns the next one. Each state decodes only the packets of its own generated serverbound enum. Any other packet ID is a decode error that disconnects that client with a reason.

## Consequences

The compiler stops code from sending play packets during login.
