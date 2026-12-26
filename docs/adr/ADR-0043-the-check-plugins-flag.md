# ADR-0043. Check the plugins without starting

## Context

An admin wants to know whether the instance will start before a restart.

## Decision

`orewyn --check-plugins` loads the plugins, resolves the graph, prints the conflict report and exits with status 0 when there are no errors, without binding the port. Warnings do not change the status. It uses the same code path as the start.
