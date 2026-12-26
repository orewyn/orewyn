# ADR-0068. Plugin code imports the SDK as orewyn

## Context

Third-party plugins need an API to write against, and the raw guest bindings are not one.

## Decision

The SDK is the package `orewyn-sdk` with the library name `orewyn`, so plugin code reads `use orewyn::prelude::*`. Its attributes and macros are in `orewyn-macros`, and its test harness is behind the feature `test`. The SDK and the templates do not link the instance.

## Consequences

A plugin developer writes `orewyn::` and never sees `orewyn_sdk`.
