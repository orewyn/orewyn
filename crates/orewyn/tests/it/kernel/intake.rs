//! What a client does is applied when it arrives, not at the next tick.

use std::time::Duration;

use orewyn::kernel::{EventSettings, Kernel};
use orewyn::model::{Acted, ClientAction, PlayerCommand, WorldSet};

use super::common::{join_rx, parts_full};

/// Long enough that no tick falls into the wait below.
const TICK: Duration = Duration::from_secs(30);

#[tokio::test]
async fn a_chat_message_does_not_wait_for_the_next_tick() {
    let (mut parts, link) = parts_full(
        Vec::new(),
        Vec::new(),
        WorldSet::default(),
        3,
        EventSettings::default(),
    );
    parts.config.tick = TICK;
    // Queued before the start, so the first tick takes the join in.
    let (uuid, mut seen) = join_rx(&link, "Ann");
    let kernel = Kernel::start(parts).unwrap();
    // What the first tick sends the new player.
    while tokio::time::timeout(Duration::from_millis(500), seen.recv())
        .await
        .is_ok()
    {}

    let said = ClientAction::Chat("between ticks".to_owned());
    link.acted(Acted::new(uuid, said).unwrap());

    let answered = async {
        while let Some(command) = seen.recv().await {
            if matches!(&command, PlayerCommand::Message(_))
                || format!("{command:?}").contains("between ticks")
            {
                return true;
            }
        }
        false
    };
    let answered = tokio::time::timeout(Duration::from_secs(10), answered).await;
    assert_eq!(answered, Ok(true));
    // The kernel thread waits for the next tick; nothing needs it to end.
    drop(kernel);
}
