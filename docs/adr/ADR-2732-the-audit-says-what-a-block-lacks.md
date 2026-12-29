# ADR-2732. The vanilla audit says what a block class lacks

## Context

[ADR-0158](ADR-0158-the-block-behaviour-contract.md) had `coverage.txt` list every block class with its family and where behaviour is missing. The gaps named old milestone numbers, and some were built since.

## Decision

`coverage.txt` lists each class with its family only. Who owns a class, whether it is done and what is missing are in the block table of the vanilla audit, which names an open issue for each gap.

## Consequences

A new block class of the game fails two tests until it has a family and an audit row. A change that closes a gap updates the audit row.
