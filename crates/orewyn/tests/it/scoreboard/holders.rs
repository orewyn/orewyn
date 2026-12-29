//! The `score_holder` and `score_holders` arguments of a plugin command (`cargo xtask
//! plugins` builds the plugin).

use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::auth::offline_uuid;

use crate::commands_typed::completions;
use crate::common;
use common::lists::{Lists, run};
use common::worlds::{join, message, seen};

/// What the player is told for `line`, as one string.
async fn told(client: &mut TestClient, line: &str) -> String {
    format!("{:?}", run(client, line).await)
}

/// Asserts that the answer to `line` is `answer`.
async fn answers(client: &mut TestClient, line: &str, answer: &str) {
    let found = run(client, line).await;
    assert!(found.contains(&message(answer)), "{line}: {found:?}");
}

#[tokio::test]
async fn a_plugin_command_takes_score_holders_as_vanilla_does() {
    let lists = Lists::new("score-holders");
    let id = offline_uuid("Ann");
    let ops = format!(r#"[{{"uuid":"{id}","name":"Ann","level":2}}]"#);
    lists.write("ops.json", &ops);
    let dir = common::packages::packages_of(&["orewyn_test_scoreboard"]);
    let instance = common::plugins::start(&dir, &lists.toml()).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;

    // A name, which need not be a player, or an online player's in any case.
    answers(&mut ann, "holders ann", r#"["Ann"]"#).await;
    answers(&mut ann, "holders Zed", r#"["Zed"]"#).await;
    answers(&mut ann, "holders #half", r##"["#half"]"##).await;
    answers(&mut ann, "holders @a", r#"["Ann", "Bob"]"#).await;
    answers(&mut ann, "holders @a[name=Bob, limit=1]", r#"["Bob"]"#).await;
    answers(&mut ann, "holder Zed", "Zed").await;

    // `*` is everyone with a score.
    let nobody = "No relevant score holders could be found";
    assert!(told(&mut ann, "holders *").await.contains(nobody));
    run(&mut ann, "setup").await;
    answers(&mut ann, "holders *", r#"["Ann"]"#).await;
    assert!(told(&mut ann, "holder *").await.contains(nobody));

    let many = told(&mut ann, "holder @a").await;
    assert!(many.contains("Only one entity is allowed"), "{many}");
    let none = told(&mut ann, "holders @e[type=cow]").await;
    assert!(none.contains("No entity was found"), "{none}");
    let refused = told(&mut bob, "holders @a").await;
    assert!(refused.contains("Selector not allowed"), "{refused}");

    // `execute` resolves them for each of those that it runs as.
    let each = run(&mut ann, "execute as @a run holder @s").await;
    for name in ["Ann", "Bob"] {
        assert!(each.contains(&message(name)), "{each:?}");
    }

    let offered = completions(&mut ann, "/holders ").await;
    for word in ["Ann", "Bob", "@a", "@e"] {
        assert!(offered.iter().any(|o| o == word), "{word}: {offered:?}");
    }
    instance.shutdown().await;
}
