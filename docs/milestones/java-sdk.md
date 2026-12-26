# Milestone: Java SDK

This is the prompt for the Java SDK milestone. It follows the roadmap entry "Java SDK, if the Java to WebAssembly component toolchain is ready". A second kind of seed grows in the same soil.

Status: planned on 2026-12-21. Not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the Java SDK milestone of orewyn, on top of the security review milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: a Java developer writes an orewyn plugin with the same contracts as a Rust one, or the owner has clear evidence that this must wait.

Project context:

- The gap is output for WASI and the component model ([plugins](../design/plugins.md)). Checked on 2026-12-21, it is still open:
  - GraalVM Web Image is experimental and its modules need a JavaScript host ([docs](https://www.graalvm.org/dev/reference-manual/web-image/)). WASI output is planned ([wasi.dev](https://wasi.dev/languages), [issue](https://github.com/oracle/graal/issues/9762)).
  - `wit-bindgen` removed its Java generator, because the TeaVM-WASI fork it used was not maintained ([README](https://github.com/bytecodealliance/wit-bindgen#guest-java)).
- So expect the readiness check to fail unless this has changed. Check again first.

## Can start

- After the Rust SDK milestone. The first step, a readiness check, can run at any time.

## Scope

In scope:

- Readiness check: build one event handler in Java as a component, and measure size, memory, start time and call time. The bindings of this one handler may be written by hand. Stop and report if it fails; do not build a compiler or keep a fork of one without the owner's approval.
- If ready: bindings from `orewyn-witgen`, an SDK with events, queries, contracts and testing, templates, `cargo orewyn` support, guides and skills.

Out of scope:

- The Bukkit converter (after the stable release).

## Design and rules

- No change to contracts for Java. A Java plugin looks like any other component to the host.
- A memory quota for each Java plugin, because it carries its runtime. The quota counts the Wasm GC heap as well as linear memory.

## Shared and reused code

Reuse:

- `wit/` and `orewyn-witgen`: one new emitter for Java. The contract model and the version rules stay shared with Rust.
- `cargo orewyn`, `orewyn-sdk-test` and the scenarios of the Rust templates: a Java template must pass the same scenario and give the same observation log as its Rust twin.
- The example plugins and `orewyn-bench` scenarios for the Rust and Java comparison.

Build for later:

- The emitter split in `orewyn-witgen` (model, then one emitter for each language), which later SDK languages and the Java plugin converter (after the stable release) need.
- The readiness check as a `cargo xtask` command with pinned tool versions, so it can run again when a toolchain changes.

## Testing

Integration tests assert what a client observes.

- If ready: the templates build and pass in the checks; the scope harness works for Java plugins.

## Benchmarks

- The same plugin in Rust and Java.

## Docs and decisions

- `docs/guides/sdk/` for Java, `docs/design/plugins.md`.
- Skills: the plugin skills get Java examples.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Either the SDK builds the templates, or the readiness report shows why not and the stable release goes without it.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. Readiness check and report. 2. Only then the SDK.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The design says Java can follow the stable release. A failed readiness check does not block the API freeze milestone.
