//! Commands that a plugin declares in code: typed arguments and the answer.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::only;
use common::lists::{Lists, may, run};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};

#[tokio::test]
async fn a_command_method_gets_typed_arguments_and_its_return_is_the_answer() {
    let lists = Lists::new("typed");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands", "");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    // The literal wins over `<name:word>`, whatever order the code has them in.
    assert_eq!(run(&mut bob, "kit list").await, [message("list of kits")]);
    assert_eq!(run(&mut bob, "kit iron").await, [message("show iron")]);
    // A syntax above the sender's level does not exist for the sender.
    assert!(may(&ann, "kit give <who>") && !may(&bob, "kit give"));
    let gave = format!("{:?}", run(&mut ann, "kit give @a 3 true").await);
    assert!(gave.contains("give 2 3 true"), "{gave}");
    assert!(gave.contains("nothing to give"), "{gave}");
    assert_eq!(
        run(&mut ann, "kit give Zed 3 true").await,
        [message("No player was found")]
    );
    ann.command("tp Bob 10 70 10").await.unwrap();
    seen(&mut bob, 800).await;
    let at = format!("{:?}", run(&mut bob, "kit at ~ ~1 5 over  there").await);
    assert!(at.contains("at 10.5 71 5.5: over  there"), "{at}");
    // A whole x or z is the middle of the block; written with a point, it stays.
    let at = format!("{:?}", run(&mut bob, "kit at 10 71 5.0 x").await);
    assert!(at.contains("at 10.5 71 5: x"), "{at}");
    instance.shutdown().await;
}
