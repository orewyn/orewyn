# i1524. orewyn is standalone

Status: accepted

## Context

The owner: orewyn is standalone, and plugins and the SDK are additions to it. Code, comments, decisions and guides here named a product that is built on orewyn and linked into its repository, so the platform read as if it were shaped around one plugin.

## Decision

This repository names no plugin or product built on orewyn and depends on none ([principles](../design/principles.md#standalone)). Capabilities that such a product asked for stay, as generic host capabilities. The standards check refuses the names of the known products in every tracked file, beside its refusal of a Satchel dependency ([ADR i0552](i0552-the-sdk-stands-without-satchel.md)); the check is the one file that spells them. The record of a plugin that left this repository (ADR 0640) is deleted: its history is in git and in that plugin's own repository.

## Consequences

A new product built on orewyn adds its names to the check. Links from here to another product's design are gone, so the reason for a capability is written here in its own words.
