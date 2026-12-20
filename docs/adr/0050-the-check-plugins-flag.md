# 0050. The --check-plugins flag

Status: accepted

## Context

An admin changes a config and wants to know whether the instance will start before they restart it.

## Decision

`loam-server --check-plugins` loads the plugins, resolves the graph, runs the conflict report, prints it and exits with status 0 when there are no errors, without binding the port. Warnings do not change the status.

## Consequences

The same code path as the start decides, so the check cannot disagree with the start.
