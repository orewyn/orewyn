//! The grey line that operators and the console see for another's command, as in vanilla.

use crate::common;
use crate::common::scene;

use super::commands::replies::reply;
use common::answers::{answered, up_to_now};
use common::clients::only;
use common::lists::{Lists, offline};
use common::logs;
use common::plugins;
use common::rcon;
use common::worlds::{join, message};
use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Seen, TestClient};

/// Lists where Ann and Bob are operators.
fn two_operators(name: &str) -> Lists {
    let lists = Lists::new(name);
    let operator = |who: &str| {
        let id = offline_uuid(who);
        format!(r#"{{"uuid":"{id}","name":"{who}","level":2}}"#)
    };
    let ops = format!("[{},{}]", operator("Ann"), operator("Bob"));
    lists.write("ops.json", &ops);
    lists
}

/// The messages that a client has heard up to now.
async fn heard(instance: &Instance, client: &mut TestClient) -> Vec<Seen> {
    messages(up_to_now(instance, client).await)
}

fn messages(mut got: Vec<Seen>) -> Vec<Seen> {
    got.retain(|s| matches!(s, Seen::Message(_)));
    got
}

#[tokio::test]
async fn other_operators_hear_what_changed_until_the_rule_is_off() {
    let lists = two_operators("feedback");
    let instance = common::start(&(scene::line() + &offline(&lists, rcon::CONFIG))).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let (mut cat, _) = join(&instance, "Cat").await;
    for client in [&mut ann, &mut bob, &mut cat] {
        heard(&instance, client).await;
    }

    let answer = messages(answered(&mut ann, "time set noon").await);
    assert_eq!(answer, [message("Set the time to 6000")]);
    let told = message("[gray][Ann: Set the time to 6000]");
    assert_eq!(heard(&instance, &mut bob).await, [told]);
    assert_eq!(heard(&instance, &mut cat).await, []);

    // A question and a failure concern nobody else.
    answered(&mut ann, "time query daytime").await;
    answered(&mut ann, "give Ann no_such_item").await;
    assert_eq!(heard(&instance, &mut bob).await, []);

    instance.command("time set night");
    let told = [message("[gray][Server: Set the time to 13000]")];
    assert_eq!(heard(&instance, &mut ann).await, told);
    assert_eq!(heard(&instance, &mut bob).await, told);
    let mut admin = rcon::logged_in(&instance).await;
    assert_eq!(admin.run("time set day").await, "Set the time to 1000");
    let told = [message("[gray][Rcon: Set the time to 1000]")];
    assert_eq!(heard(&instance, &mut ann).await, told);
    assert_eq!(heard(&instance, &mut bob).await, told);
    assert_eq!(heard(&instance, &mut cat).await, []);

    // With the rule off a player hears no answer either; RCON still does.
    let off = "gamerule send_command_feedback false";
    assert_eq!(messages(answered(&mut ann, off).await), []);
    assert_eq!(messages(answered(&mut ann, "time set noon").await), []);
    assert_eq!(admin.run("time set day").await, "Set the time to 1000");
    assert_eq!(heard(&instance, &mut ann).await, []);
    assert_eq!(heard(&instance, &mut bob).await, []);
    let refused = messages(answered(&mut ann, "give Ann no_such_item").await);
    assert_eq!(refused, [message("Unknown item 'no_such_item'")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_console_and_rcon_keys_keep_operators_uninformed() {
    let lists = two_operators("feedback-keys");
    let keys = "broadcast-console-to-ops = false\nbroadcast-rcon-to-ops = false\n";
    let instance =
        common::start(&(scene::line() + &offline(&lists, &format!("{keys}{}", rcon::CONFIG))))
            .await;
    let (mut ann, _) = join(&instance, "Ann").await;
    heard(&instance, &mut ann).await;
    instance.command("time set night");
    let mut admin = rcon::logged_in(&instance).await;
    assert_eq!(admin.run("time set day").await, "Set the time to 1000");
    assert_eq!(heard(&instance, &mut ann).await, []);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_console_logs_what_players_and_rcon_changed_while_the_rule_is_on() {
    logs::capture();
    let lists = two_operators("feedback-log");
    let instance = common::start(&(scene::line() + &offline(&lists, rcon::CONFIG))).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    heard(&instance, &mut ann).await;
    let logged = |line: &str| logs::has_line(&["orewyn::console", line]);

    answered(&mut ann, "time set noon").await;
    assert!(logged("[Ann: Set the time to 6000]"));
    let mut admin = rcon::logged_in(&instance).await;
    admin.run("time set day").await;
    assert!(logged("[Rcon: Set the time to 1000]"));
    instance.command("time set night");
    up_to_now(&instance, &mut ann).await;
    answered(&mut ann, "time query daytime").await;
    assert!(!logged("[Server:"));
    assert!(!logged("[Ann: The time"));

    // The log has its own rule: the operators' lines being off does not stop it.
    answered(&mut ann, "gamerule send_command_feedback false").await;
    answered(&mut ann, "time set noon").await;
    let from = logs::lines().len();
    answered(&mut ann, "time set day").await;
    assert!(logs::has_line_since(from, &["[Ann: Set the time to 1000]"]));

    answered(&mut ann, "gamerule log_admin_commands false").await;
    let from = logs::lines().len();
    answered(&mut ann, "time set noon").await;
    admin.run("time set day").await;
    assert!(!logs::has_line_since(from, &["[Ann:"]));
    assert!(!logs::has_line_since(from, &["[Rcon:"]));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_command_is_heard_as_a_built_in_one_is() {
    logs::capture();
    let lists = two_operators("feedback-plugin");
    let dir = scene::add(only("test:commands"));
    let instance = plugins::start(&dir, &format!("{}{}", lists.toml(), rcon::CONFIG)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    heard(&instance, &mut ann).await;
    heard(&instance, &mut bob).await;
    let mut admin = rcon::logged_in(&instance).await;

    let answer = messages(reply(&mut ann, "mark 3 70 3").await);
    assert_eq!(answer, [message("Marked 3 70 3")]);
    assert_eq!(
        heard(&instance, &mut bob).await,
        [message("[gray][Ann: Marked 3 70 3]")]
    );
    let line = ["orewyn::console", "[Ann: Marked 3 70 3]", "test:commands"];
    assert!(logs::has_line(&line), "{:?}", logs::lines());
    // Under `execute as`, the name is that of the executor and the sender hears the answer.
    let answer = messages(reply(&mut ann, "execute as Bob run mark 4 70 4").await);
    assert_eq!(answer, [message("Marked 4 70 4")]);
    assert_eq!(
        heard(&instance, &mut bob).await,
        [message("[gray][Bob: Marked 4 70 4]")]
    );
    assert_eq!(admin.run("mark 5 70 5").await, "Marked 5 70 5");
    assert_eq!(
        heard(&instance, &mut bob).await,
        [message("[gray][Rcon: Marked 5 70 5]")]
    );
    heard(&instance, &mut ann).await;

    answered(&mut ann, "gamerule send_command_feedback false").await;
    heard(&instance, &mut bob).await;
    let from = logs::lines().len();
    // The plugin takes commands in their order, so it is done with this one once it has
    // answered the next, which RCON sends.
    ann.command("mark 6 70 6").await.unwrap();
    assert_eq!(admin.run("mark 7 70 7").await, "Marked 7 70 7");
    assert_eq!(heard(&instance, &mut ann).await, []);
    assert_eq!(heard(&instance, &mut bob).await, []);
    assert!(logs::has_line_since(from, &["[Ann: Marked 6 70 6]"]));

    answered(&mut ann, "gamerule log_admin_commands false").await;
    let from = logs::lines().len();
    ann.command("mark 8 70 8").await.unwrap();
    assert_eq!(admin.run("mark 9 70 9").await, "Marked 9 70 9");
    assert!(!logs::has_line_since(from, &["[Ann:"]));
    instance.shutdown().await;
}
