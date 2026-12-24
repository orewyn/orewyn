//! `host:images` through the harness: a plugin gets a PNG of its world in a later tick
//! (`cargo xtask plugins` builds the plugin).

use std::path::PathBuf;

use orewyn::tools::harness::prelude::*;

fn package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_images.wasm")
}

fn scenario(command: &str) -> Scenario {
    Scenario::new()
        .plugin(package())
        .worlds(["lobby"])
        .generated_world("lobby", "vanilla:overworld", 12_345)
        .player("alice")
        .steps(30)
        .at(3, "alice", Action::Command(command.into()))
}

#[test]
fn a_plugin_gets_a_png_of_the_size_it_asked_for() {
    scenario("shot 64 1").assert(|view| {
        assert_eq!(view.messages("alice"), ["png 64x48"]);
    });
}

#[test]
fn a_third_open_render_or_a_view_out_of_range_is_refused() {
    scenario("shot 64 3").assert(|view| {
        let mut got = view.messages("alice");
        got.sort_unstable();
        assert_eq!(
            got,
            [
                "a plugin has at most 2 renders open",
                "png 64x48",
                "png 64x48"
            ]
        );
    });
    scenario("shot 1025 1").assert(|view| {
        assert_eq!(
            view.messages("alice"),
            ["a side of a picture is 1 to 1024 pixels"]
        );
    });
}
