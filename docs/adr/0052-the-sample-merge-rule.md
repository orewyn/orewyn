# 0052. The sample merge rule

Status: accepted

## Context

In the instance plugins milestone the server list sample was a Value field, so two plugins could not both add names.

## Decision

`sample` uses Set operations (Add, Remove), and `online` and `max` accept Modify, as the design says for collections and numbers. A manifest from the instance plugins milestone that lists `sample` under `sets` means Add.

## Consequences

Two plugins can fill the hover list. A plugin that wants the whole list to be its own cannot replace the others, only remove names it knows.
