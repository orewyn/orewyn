//! Waits for the weather of the console to reach the sky.

use orewyn::instance::Instance;

use super::inventory::Player;

/// Makes it rain, or `thunder`, and waits until `player` is told that the sky is as dark as it
/// gets: the levels rise over five seconds of ticks, which a busy machine takes longer for.
pub async fn darkens(instance: &Instance, player: &mut Player, thunder: bool) {
    let (kind, level) = if thunder {
        ("thunder", 1.0)
    } else {
        ("rain", 0.0)
    };
    instance.command(&format!("weather {kind} 1000s"));
    player
        .until(|p| {
            let sky = p.client.sky();
            sky.rain >= 1.0 && sky.thunder >= level
        })
        .await;
}
