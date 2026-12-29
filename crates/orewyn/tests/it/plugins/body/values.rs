//! `attribute-value`: an attribute with everything on it (ADR-2534).

use super::{ask, body, start};
use crate::common::clock::hurry;
use crate::common::worlds::seen;

#[tokio::test]
async fn a_plugin_reads_the_full_value_of_an_attribute() {
    hurry();
    let (instance, _dir, mut ann) = start().await;
    let bare = ask(&mut ann, "values").await;
    assert_eq!(bare, "damage 1.000 speed 0.100 armor 0");

    // An iron sword adds 5 to the 1 of a bare hand.
    instance.command("give Ann iron_sword");
    seen(&mut ann, 700).await;
    let held = ask(&mut ann, "values").await;
    assert_eq!(held, "damage 6.000 speed 0.100 armor 0");

    // Speed II adds two fifths to the base that the plugin set.
    body(&mut ann, "boost").await;
    let fast = ask(&mut ann, "values").await;
    assert_eq!(fast, "damage 6.000 speed 0.350 armor 0");

    ann.command("body strong").await.unwrap();
    seen(&mut ann, 700).await;
    let strong = ask(&mut ann, "values").await;
    assert_eq!(strong, "damage 8.000 speed 0.350 armor 0");

    ann.sprint(true).await.unwrap();
    seen(&mut ann, 700).await;
    let sprinting = ask(&mut ann, "values").await;
    assert_eq!(sprinting, "damage 8.000 speed 0.455 armor 0");
}
