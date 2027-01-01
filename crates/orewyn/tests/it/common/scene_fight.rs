//! More of [`super::scene`], for the tests of fights.

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use super::answers::up_to_now;
use super::clock::ticks_pass;

/// What `client` sees until what was arranged before has taken effect: a scene takes effect
/// after its tick.
pub async fn done(instance: &Instance, client: &mut TestClient) -> Vec<Seen> {
    ticks_pass(instance, 2).await;
    up_to_now(instance, client).await
}

/// [`super::scene::effect`] without particles.
pub fn hidden_effect(instance: &Instance, who: &str, effect: &str, seconds: i32, amplifier: u8) {
    instance.command(&format!(
        "scene effect {who} {effect} {seconds} {amplifier} hidden"
    ));
}

/// Makes `who` an operator, or with `on` false takes that away.
pub fn operator(instance: &Instance, who: &str, on: bool) {
    let state = if on { "on" } else { "off" };
    instance.command(&format!("scene operator {who} {state}"));
}
