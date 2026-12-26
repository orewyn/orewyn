//! The Rust blocks of the SDK guides are compiled as doctests, so they cannot go stale.

macro_rules! guide {
    ($name:ident, $file:literal) => {
        #[doc = include_str!(concat!("../../../docs/guides/sdk/", $file))]
        struct $name;
    };
}
guide!(GettingStarted, "getting-started.md");
guide!(Concepts, "concepts.md");
guide!(Events, "events.md");
guide!(Contracts, "contracts.md");
guide!(Data, "data.md");
guide!(Scopes, "scopes.md");
guide!(Reload, "reload.md");
guide!(Testing, "testing.md");
guide!(Limits, "limits.md");
guide!(Generators, "generators.md");
guide!(Mobs, "mobs.md");
guide!(Blocks, "blocks.md");
guide!(Telemetry, "telemetry.md");
