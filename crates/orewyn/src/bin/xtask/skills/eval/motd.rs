//! Added to a plugin crate by `cargo xtask skill-eval check 1` and removed afterwards.

use orewyn::tools::harness::prelude::*;

#[test]
fn the_motd_says_how_many_players_are_online() {
    // The harness allows 8 connections from one address, the status ping among them.
    for count in [5_usize, 7] {
        let mut scenario = Scenario::new().plugin_under_test().steps(12).status_at(8);
        for n in 0..count {
            scenario = scenario.player(&format!("p{n}"));
        }
        scenario.assert(|view| {
            // The observation is `description | version | online N | names`.
            let motd = view.statuses()[0].value.split(" | ").next().unwrap_or_default();
            // A whole number: "245 visits" does not say 5.
            let mut numbers = motd.split(|c: char| !c.is_ascii_digit());
            assert!(numbers.any(|n| n == count.to_string()), "{count} players, MOTD: {motd}");
        });
    }
}
