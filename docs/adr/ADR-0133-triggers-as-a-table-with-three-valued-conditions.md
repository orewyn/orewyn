# ADR-0133. Triggers are a table and conditions have three values

## Context

Vanilla has 58 triggers with similar conditions. Some conditions cannot be checked, and an event may not carry every fact.

## Decision

- Each trigger is a file in `trigger/types/` that lists its condition fields, what each is checked against and its index subject. One compiler and one evaluator serve all of them.
- An event is a `Trigger` and a tree of facts.
- A condition is true, false or unknown (Kleene logic): unknown never grants and is reported as `undecided`. A missing fact is unknown; `Fact::Absent` means there is nothing there, and is false.
- The catalogue lists the parts that cannot be checked, and a test compares the list for the vanilla data with `unsupported.txt`. The `External` trait is the seam through which a loot-condition engine can answer them.

## Consequences

A new trigger is one file and one table line. A forgotten fact shows as `undecided`, not as a wrong grant. Facts are looked up by name, so the compiler does not check that an event carries the right ones.
