# 0007. A typestate connection state machine

Status: accepted

## Context

A packet that is valid in one state is invalid in another. A state machine held in a mutable enum lets code handle a packet in the wrong state by mistake.

## Decision

Each connection state is its own type: handshake, status, login, configuration and play. A state consumes itself and returns the next state. Each state decodes only the packets of its own generated serverbound enum. Any other packet ID is a decode error that disconnects that client with a reason.

## Consequences

The compiler stops code from sending play packets during login. State transitions are visible in function signatures.
