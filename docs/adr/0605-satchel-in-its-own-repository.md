# 0605. Satchel in its own repository

Status: superseded in part by [ADR i0552](i0552-the-sdk-stands-without-satchel.md): orewyn no longer depends on Satchel, and its guide and skill moved to orewyn/satchel

## Context

The helpers of `orewyn-kit` ([ADR 0113](0113-the-orewyn-kit-crate.md)) depend on no orewyn crate. The project is moving such parts out of this repository, so that each is checked and versioned on its own.

## Decision

- The helpers are the crate `satchel` (first named `orewyn-satchel`) in [orewyn/satchel](https://github.com/orewyn/satchel), made from orewyn/template. Their guides, design and decisions moved with them.
- `orewyn-sdk` depends on it by git, pinned to one commit, and re-exports it as `orewyn::satchel`. Nothing else in this repository depends on it directly.
- The repository is private, so `.cargo/config.toml` makes Cargo fetch with the git program, which has the user's credentials, and `deny.toml` allows this one git source.
- The skill `orewyn-satchel` stays here: it teaches the SDK.
- orewyn/satchel is a SHA-256 repository. Until a released Cargo fetches those, `tools/sha256-cargo.sh` builds Cargo from [rust-lang/cargo#16939](https://github.com/rust-lang/cargo/pull/16939), stacked on [#17963](https://github.com/rust-lang/cargo/pull/17963), into a toolchain that this checkout uses (the owner chose the Cargo of #17963, which alone does not fetch).

## Consequences

A change to a helper is a pull request in orewyn/satchel, then one here that moves the pinned commit. A plugin outside this repository needs read access to orewyn/satchel, and Cargo's `git-fetch-with-cli` if its git credentials are not otherwise visible to Cargo. `ponytail:` the pin moves by hand. Upgrade path: `cargo xtask` moves it and runs the skill check.
