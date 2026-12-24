//! The grey line that operators and the console see for another's command, as in vanilla.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::lists::{Lists, offline, run};
use common::logs;
use common::rcon::Rcon;
use common::worlds::{join, message, seen};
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

/// The messages that a client hears in the next moments.
async fn heard(client: &mut TestClient) -> Vec<Seen> {
    let mut got = seen(client, 400).await;
    got.retain(|s| matches!(s, Seen::Message(_)));
    got
}

fn messages(mut got: Vec<Seen>) -> Vec<Seen> {
    got.retain(|s| matches!(s, Seen::Message(_)));
    got
}

#[tokio::test]
async fn other_operators_hear_what_changed_until_the_rule_is_off() {
    let lists = two_operators("feedback");
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let instance = common::start(&offline(&lists, rcon)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let (mut cat, _) = join(&instance, "Cat").await;
    for client in [&mut ann, &mut bob, &mut cat] {
        heard(client).await;
    }

    let answer = messages(run(&mut ann, "time set noon").await);
    assert_eq!(answer, [message("Set the time to 6000")]);
    let told = message("[gray][Ann: Set the time to 6000]");
    assert_eq!(heard(&mut bob).await, [told]);
    assert_eq!(heard(&mut cat).await, []);

    // A question and a failure concern nobody else.
    run(&mut ann, "time query daytime").await;
    run(&mut ann, "give Ann no_such_item").await;
    assert_eq!(heard(&mut bob).await, []);

    instance.command("time set night");
    let told = [message("[gray][Server: Set the time to 13000]")];
    assert_eq!(heard(&mut ann).await, told);
    assert_eq!(heard(&mut bob).await, told);
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    assert_eq!(admin.run("time set day").await, "Set the time to 1000");
    let told = [message("[gray][Rcon: Set the time to 1000]")];
    assert_eq!(heard(&mut ann).await, told);
    assert_eq!(heard(&mut bob).await, told);
    assert_eq!(heard(&mut cat).await, []);

    // With the rule off a player hears no answer either; RCON still does.
    let off = "gamerule send_command_feedback false";
    assert_eq!(messages(run(&mut ann, off).await), []);
    assert_eq!(messages(run(&mut ann, "time set noon").await), []);
    assert_eq!(admin.run("time set day").await, "Set the time to 1000");
    assert_eq!(heard(&mut ann).await, []);
    assert_eq!(heard(&mut bob).await, []);
    let refused = messages(run(&mut ann, "give Ann no_such_item").await);
    assert_eq!(refused, [message("Unknown item 'no_such_item'")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_console_and_rcon_keys_keep_operators_uninformed() {
    let lists = two_operators("feedback-keys");
    let keys = "broadcast-console-to-ops = false\nbroadcast-rcon-to-ops = false\n\
                [rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let instance = common::start(&offline(&lists, keys)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    heard(&mut ann).await;
    instance.command("time set night");
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    assert_eq!(admin.run("time set day").await, "Set the time to 1000");
    assert_eq!(heard(&mut ann).await, []);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_console_logs_what_players_and_rcon_changed_while_the_rule_is_on() {
    logs::capture();
    let lists = two_operators("feedback-log");
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let instance = common::start(&offline(&lists, rcon)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    heard(&mut ann).await;
    let logged = |line: &str| logs::has_line(&["orewyn::console", line]);

    run(&mut ann, "time set noon").await;
    assert!(logged("[Ann: Set the time to 6000]"));
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    admin.run("time set day").await;
    assert!(logged("[Rcon: Set the time to 1000]"));
    instance.command("time set night");
    run(&mut ann, "time query daytime").await;
    assert!(!logged("[Server:"));
    assert!(!logged("[Ann: The time"));

    // The log has its own rule: the operators' lines being off does not stop it.
    run(&mut ann, "gamerule send_command_feedback false").await;
    run(&mut ann, "time set noon").await;
    let from = logs::lines().len();
    run(&mut ann, "time set day").await;
    assert!(logs::has_line_since(from, &["[Ann: Set the time to 1000]"]));

    run(&mut ann, "gamerule log_admin_commands false").await;
    let from = logs::lines().len();
    run(&mut ann, "time set noon").await;
    admin.run("time set day").await;
    assert!(!logs::has_line_since(from, &["[Ann:"]));
    assert!(!logs::has_line_since(from, &["[Rcon:"]));
    instance.shutdown().await;
}
