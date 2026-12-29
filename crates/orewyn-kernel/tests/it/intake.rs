//! What a client does is applied when it arrives, not at the next tick. So are joins,
//! leaves, client changes and console lines, in order with the actions.

use std::time::Duration;

use orewyn_kernel::{EventSettings, Kernel, KernelParts};
use orewyn_model::model::{
    Acted, ClientAction, ClientChange, EdgeLink, HostReply, PlayerCommand, WorldSet,
};
use tokio::sync::mpsc::Receiver;
use uuid::Uuid;

use super::common::{join, join_rx, parts_full};

/// Long enough that no tick falls into the wait below.
const TICK: Duration = Duration::from_secs(30);

#[tokio::test]
async fn a_chat_message_does_not_wait_for_the_next_tick() {
    let (mut parts, link) =
        parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    parts.config.tick = TICK;
    // Queued before the start, so the first tick takes the join in.
    let (uuid, mut seen) = join_rx(&link, "Ann");
    let kernel = Kernel::start(parts).unwrap();
    // What the first tick sends the new player.
    while tokio::time::timeout(Duration::from_millis(500), seen.recv())
        .await
        .is_ok()
    {}

    let said = ClientAction::Chat(orewyn_model::model::ChatMessage::plain("between ticks"));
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

/// A kernel whose next tick is far away, after `before` was queued for its first one.
/// Returns once the first tick has sent what it had for `player`.
async fn started(parts: KernelParts, player: &mut Receiver<PlayerCommand>) -> Kernel {
    let kernel = Kernel::start(parts).unwrap();
    while tokio::time::timeout(Duration::from_millis(500), player.recv())
        .await
        .is_ok()
    {}
    kernel
}

/// A kernel with Ann in play.
async fn with_ann() -> (Kernel, EdgeLink, Uuid, Receiver<PlayerCommand>) {
    let (mut parts, link) =
        parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    parts.config.tick = TICK;
    let (ann, mut seen) = join_rx(&link, "Ann");
    let kernel = started(parts, &mut seen).await;
    (kernel, link, ann, seen)
}

fn chat(link: &EdgeLink, player: Uuid, text: &str) {
    let said = ClientAction::Chat(orewyn_model::model::ChatMessage::plain(text));
    link.acted(Acted::new(player, said).unwrap());
}

/// Whether the player gets a command that names `text` long before the next tick.
async fn hears(player: &mut Receiver<PlayerCommand>, text: &str) -> bool {
    let heard = async {
        while let Some(command) = player.recv().await {
            if format!("{command:?}").contains(text) {
                return true;
            }
        }
        false
    };
    tokio::time::timeout(Duration::from_secs(10), heard).await == Ok(true)
}

#[tokio::test]
async fn a_join_does_not_wait_for_the_next_tick() {
    let (kernel, link, _, _ann) = with_ann().await;
    let (bob, mut seen) = join_rx(&link, "Bob");
    chat(&link, bob, "just arrived");
    assert!(hears(&mut seen, "just arrived").await);
    drop(kernel);
}

#[tokio::test]
async fn a_console_line_does_not_wait_for_the_next_tick() {
    let (kernel, link, _, _ann) = with_ann().await;
    let answer = tokio::time::timeout(Duration::from_secs(10), link.rcon("list".to_owned()));
    assert!(answer.await.expect("no answer before the tick").is_ok());
    drop(kernel);
}

#[tokio::test]
async fn a_client_change_holds_no_action_back() {
    let (kernel, link, ann, mut seen) = with_ann().await;
    let bob = join(&link, "Bob");
    link.client(bob, ClientChange::Latency(7));
    chat(&link, ann, "not held");
    assert!(hears(&mut seen, "not held").await);
    drop(kernel);
}

/// Asking what completes a console line counted as a player event that was never queued, so
/// once it was taken, actions waited for ticks from then on.
#[tokio::test]
async fn a_completion_holds_no_action_back() {
    let (mut parts, link) =
        parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    parts.config.tick = TICK;
    let (ann, mut seen) = join_rx(&link, "Ann");
    // Queued before the start, so the first tick takes the question.
    drop(link.console_complete("li".to_owned()));
    let kernel = started(parts, &mut seen).await;
    chat(&link, ann, "after tab");
    assert!(hears(&mut seen, "after tab").await);
    drop(kernel);
}

#[tokio::test]
async fn what_a_player_said_before_leaving_is_heard() {
    let (mut parts, link) =
        parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    parts.config.tick = TICK;
    let (_, mut seen) = join_rx(&link, "Ann");
    // All queued before the start, so the first tick takes them in.
    let bob = join(&link, "Bob");
    chat(&link, bob, "goodbye all");
    link.left(bob);
    let kernel = Kernel::start(parts).unwrap();
    assert!(hears(&mut seen, "goodbye all").await);
    drop(kernel);
}

/// A reply was queued without being counted, so every later event took a wrong place among
/// the actions, and what a new player did came before their join.
#[tokio::test]
async fn a_reply_to_a_plugin_keeps_the_order_of_joins_and_actions() {
    let (mut parts, link) =
        parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    parts.config.tick = TICK;
    let (_, mut seen) = join_rx(&link, "Ann");
    let reply = HostReply {
        plugin: "t:p".to_owned(),
        ticket: 1,
        bytes: Vec::new(),
    };
    link.database(Box::new(reply)).unwrap();
    let bob = join(&link, "Bob");
    chat(&link, bob, "first words");
    let kernel = Kernel::start(parts).unwrap();
    assert!(hears(&mut seen, "first words").await);
    drop(kernel);
}
