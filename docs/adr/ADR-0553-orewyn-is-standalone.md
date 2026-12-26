# ADR-0553. orewyn is standalone

## Context

orewyn is standalone, and plugins and the SDK are additions to it. A platform that names a product built on it reads as if it were shaped around one plugin.

## Decision

This repository names no plugin or product built on orewyn and depends on none. Capabilities that such a product asks for are generic host capabilities, and the reason for them is written here in its own words. The standards check refuses the names of the known products in every tracked file, beside its refusal of a cooper dependency ([ADR-0386](ADR-0386-the-sdk-stands-without-cooper.md)). The check is the one file that spells them.

## Consequences

A new product built on orewyn adds its names to the check.
