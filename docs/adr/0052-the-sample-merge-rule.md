# 0052. The sample merge rule

Status: accepted

## Context

In 0.0.2 the server list sample was a Value field, so two plugins could not both add names.

## Decision

`sample` uses Set operations (Add, Remove), and `online` and `max` accept Modify, as the design says for collections and numbers. A 0.0.2 manifest that lists `sample` under `sets` means Add.

## Consequences

Two plugins can fill the hover list. A plugin that wants the whole list to be its own cannot replace the others, only remove names it knows.
