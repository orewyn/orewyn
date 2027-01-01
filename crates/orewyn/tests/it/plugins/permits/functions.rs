//! A function that a player calls keeps what is denied to that player
//! ([ADR-3566](../../../../../../docs/adr/ADR-3566-a-function-keeps-the-denials-of-the-player-who-calls-it.md)).

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

use super::said;
use crate::common::answers::{answered, seen_until, up_to_now};
use crate::common::beds::stand;
use crate::common::building::world;
use crate::common::clock::count_ticks;
use crate::common::folders::pack_meta;
use crate::common::lists::Lists;
use crate::common::plugins::{self, Dir};
use crate::common::scene;
use crate::common::worlds::message;

const FUNCTIONS: [(&str, &str); 10] = [
    ("both", "say denied\ntellraw @a \"ran\""),
    ("outer", "function t:both"),
    ("yes", "say denied\nreturn 1"),
    ("macro", "$$(line)\ntellraw @a \"ran\""),
    ("select", "msg @a denied\nsay ran"),
    ("through", "as-me say denied\ntellraw @a \"ran\""),
    ("apart", "as-me-apart say denied\ntellraw @a \"ran\""),
    ("later", "as-me-later say denied"),
    ("later-call", "as-me-later function t:both"),
    ("call", "as-me-function t:both"),
];

/// A data pack of [`FUNCTIONS`], a tag of one and an advancement that rewards one.
fn pack(folder: &Path) {
    pack_meta(folder, "tests");
    let root = folder.join("datapacks/tests/data/t");
    let write = |path: String, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for (name, text) in FUNCTIONS {
        write(format!("function/{name}.mcfunction"), text);
    }
    write(
        "tags/function/group.json".to_owned(),
        "{\"values\":[\"t:both\"]}",
    );
    write(
        "advancement/reward.json".to_owned(),
        "{\"criteria\":{\"have\":{\"trigger\":\"minecraft:inventory_changed\",\
         \"conditions\":{\"items\":[{\"items\":\"minecraft:stick\"}]}}},\
         \"rewards\":{\"function\":\"t:both\"}}",
    );
    for (name, item) in [("call", "apple"), ("later", "bread")] {
        write(
            format!("advancement/{name}.json"),
            &format!(
                "{{\"criteria\":{{\"have\":{{\"trigger\":\"minecraft:inventory_changed\",\
                 \"conditions\":{{\"items\":[{{\"items\":\"minecraft:{item}\"}}]}}}}}},\
                 \"rewards\":{{\"function\":\"t:{name}\"}}}}"
            ),
        );
    }
}

/// An instance with the plugin that sets permissions, Ann as an operator and Bob beside her.
async fn start(name: &str) -> (Lists, tempfile::TempDir, Dir, Instance, [TestClient; 2]) {
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path());
    let lists = Lists::new(name);
    let spam = "command-spam-threshold-seconds = 1000\n";
    let place = world("creative", 0.5, Some(folder.path()));
    let toml = format!("{}{spam}{place}", lists.toml());
    let packages =
        crate::common::packages::packages_of(&["orewyn_test_permits", "orewyn_test_clients"]);
    let dir = scene::add(crate::common::clients::only_in(packages, "test:commands"));
    let config = plugins::config(&dir, &toml);
    let providers = crate::common::building::providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let ann = stand(&instance, "Ann", 0.5).await;
    let bob = stand(&instance, "Bob", 1.5).await;
    (lists, folder, dir, instance, [ann, bob])
}

/// Whether the messages that `line` brings hold `ran`, and none that ends in `denied`.
fn check(seen: &[Seen], line: &str) {
    let messages: Vec<&String> = seen
        .iter()
        .filter_map(|s| match s {
            Seen::Message(text) => Some(text),
            _ => None,
        })
        .collect();
    assert!(
        messages.iter().any(|m| m.ends_with("ran")),
        "{line}: {messages:?}"
    );
    assert!(
        !messages.iter().any(|m| m.ends_with("denied")),
        "{line}: {messages:?}"
    );
}

async fn keeps(client: &mut TestClient, line: &str) {
    let seen = answered(client, line).await;
    check(&seen, line);
}

async fn forbid(operator: &mut TestClient, who: &str, names: &str) {
    let done = format!("set {names}");
    said(operator, &format!("forbid {who} {names}"), &done).await;
}

#[tokio::test]
async fn a_called_function_keeps_the_denials_of_its_caller() {
    let (_lists, _folder, _dir, instance, [mut ann, _bob]) = start("denied-function").await;
    forbid(&mut ann, "Ann", "orewyn:command.say").await;
    for line in [
        "function t:both",
        "function t:outer",
        "function #t:group",
        "execute run function t:both",
        "return run function t:both",
        "execute if function t:yes run tellraw @a \"ran\"",
        "function t:macro {line:\"say denied\"}",
        "function t:through",
        "function t:apart",
    ] {
        keeps(&mut ann, line).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_called_function_keeps_a_denied_right_of_operators() {
    let (_lists, _folder, _dir, instance, [mut ann, _bob]) = start("denied-right").await;
    forbid(&mut ann, "Ann", "orewyn:selector").await;
    keeps(&mut ann, "function t:select").await;
    instance.shutdown().await;
}

/// The commands of a function run up to its level for a player who is no operator, less what
/// is denied to them, also through a plugin.
#[tokio::test]
async fn a_player_of_no_level_runs_what_is_not_denied() {
    let (_lists, _folder, _dir, instance, [mut ann, mut bob]) = start("denied-level").await;
    let function = "orewyn:command.function";
    let allowed = format!("set {function}");
    said(&mut ann, &format!("permit Bob {function}"), &allowed).await;
    for line in ["function t:both", "function t:through", "function t:apart"] {
        let seen = answered(&mut bob, line).await;
        let wanted = message("[Bob] denied");
        assert!(seen.contains(&wanted), "{line}: {seen:?}");
    }
    // What Bob's functions said reached Ann too.
    up_to_now(&instance, &mut ann).await;
    let both = format!("judge Bob {function} orewyn:command.say");
    said(&mut ann, &both, "set orewyn:command.say").await;
    for line in ["function t:both", "function t:through", "function t:apart"] {
        keeps(&mut bob, line).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_reward_and_a_sign_run_their_function_whatever_is_denied() {
    let (_lists, _folder, _dir, instance, [mut ann, _bob]) = start("denied-given").await;
    forbid(&mut ann, "Ann", "orewyn:command.say").await;
    let wanted = message("[Ann] denied");
    let ran = |seen: &[Seen]| seen.contains(&wanted);

    scene::give(&instance, "Ann", "stick", 1);
    seen_until(&mut ann, ran).await;

    let click = "{text:\"go\",click_event:{action:\"run_command\",command:\"function t:both\"}}";
    let front = format!("{{messages:[{click},\"\",\"\",\"\"]}}");
    let text = format!("{{allow_op_features:1b,front_text:{front}}}");
    scene::block(&instance, [1, 63, 0], &format!("oak_sign{text}"));
    up_to_now(&instance, &mut ann).await;
    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    seen_until(&mut ann, ran).await;
    instance.shutdown().await;
}

/// A line that a plugin runs after its command has ended keeps what is denied to the caller of
/// the function that ran the command, also for a player below the level of functions.
#[tokio::test]
async fn a_later_line_of_a_called_function_keeps_the_denials() {
    let (_lists, _folder, _dir, instance, [mut ann, mut bob]) = start("denied-later").await;
    let function = "orewyn:command.function";
    let both = format!("judge Bob {function} orewyn:command.say");
    said(&mut ann, &both, "set orewyn:command.say").await;
    forbid(&mut ann, "Ann", "orewyn:command.say").await;
    let ran = |seen: &[Seen]| seen.iter().any(|s| said_ran(s));
    for client in [&mut ann, &mut bob] {
        for line in ["function t:later", "function t:later-call"] {
            client.command(line).await.unwrap();
            check(&seen_until(client, ran).await, line);
        }
    }
    instance.shutdown().await;
}

fn said_ran(seen: &Seen) -> bool {
    matches!(seen, Seen::Message(text) if text.ends_with("ran"))
}

/// What a sign or a reward starts keeps its rights: in the functions that a plugin runs for
/// it, and in the lines that a plugin runs after its command.
#[tokio::test]
async fn a_plugin_command_of_a_reward_or_a_sign_keeps_their_rights() {
    let (_lists, _folder, _dir, instance, [mut ann, _bob]) = start("denied-plugin-given").await;
    forbid(&mut ann, "Ann", "orewyn:command.say").await;
    let wanted = message("[Ann] denied");
    let ran = |seen: &[Seen]| seen.contains(&wanted);

    for item in ["apple", "bread"] {
        scene::give(&instance, "Ann", item, 1);
        seen_until(&mut ann, ran).await;
    }

    let signs = [
        "as-me say denied",
        "as-me-function t:both",
        "as-me-later say denied",
    ];
    for (x, command) in (1..).zip(signs) {
        let click =
            format!("{{text:\"go\",click_event:{{action:\"run_command\",command:\"{command}\"}}}}");
        let front = format!("{{messages:[{click},\"\",\"\",\"\"]}}");
        let text = format!("{{allow_op_features:1b,front_text:{front}}}");
        scene::block(&instance, [x, 63, 0], &format!("oak_sign{text}"));
        up_to_now(&instance, &mut ann).await;
        ann.use_item_on([x, 63, 0], BlockFace::Up, x).await.unwrap();
        seen_until(&mut ann, ran).await;
    }
    instance.shutdown().await;
}
