# 0181. Triggers are a table and conditions have three values

Status: accepted

## Context

Vanilla has 58 triggers with similar conditions. orewyn has no item components or full entities yet, so some conditions cannot be checked, and an event may not carry every fact.

## Decision

Each trigger is a file in `trigger/types/` that lists its condition fields, what each is checked against and its index subject; one compiler and one evaluator serve all of them. An event is a `Trigger` and a tree of facts. A condition is true, false or unknown (Kleene logic): unknown never grants and is reported as `undecided`. A missing fact is unknown; `Fact::Absent` means there is nothing there, and is false. Parts that cannot be checked are listed by the catalogue, and a test compares the list for the vanilla data with `tests/unsupported.txt`. The `External` trait is the seam through which a loot-condition engine can answer them.

## Consequences

A new trigger is one file and one table line. Events are data, so a kernel change that forgets a fact shows as `undecided`, not as a wrong grant. Facts are looked up by name, so the compiler does not check that an event carries the right ones; each trigger file names them. Four vanilla criteria cannot be earned until item components exist.
