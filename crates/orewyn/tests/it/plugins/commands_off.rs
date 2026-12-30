//! `commands.disabled` turns off a command of a plugin as it does a built-in one
//! ([ADR-3425](../../../../docs/adr/ADR-3425-any-command-can-be-turned-off.md)).

use crate::common;

use common::clients::only;
use common::plugins;
use common::rcon::Rcon;

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

/// What RCON is answered to each line with `off` turned off.
async fn answers(off: &str, lines: &[&str]) -> (Vec<String>, Vec<String>) {
    let extra = format!("{RCON}[commands]\ndisabled = {off}\n");
    let instance = plugins::start(&only("test:commands"), &extra).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    let mut answers = Vec::new();
    for line in lines {
        answers.push(admin.run(line).await);
    }
    let offered = instance.completer().complete("").await.unwrap().items;
    instance.shutdown().await;
    (answers, offered)
}

#[tokio::test]
async fn a_command_of_a_plugin_that_is_off_does_not_exist() {
    let lines = ["census", "roll", "version", "execute run census"];
    let (got, offered) = answers("[\"census\", \"version\"]", &lines).await;
    for name in &lines[..3] {
        assert!(!offered.contains(&(*name).to_owned()), "{offered:?}");
    }
    for (line, answer) in lines.iter().zip(&got) {
        assert!(
            answer.starts_with("Unknown or incomplete command"),
            "{line}: {answer}"
        );
    }
}

#[tokio::test]
async fn an_alias_that_is_off_goes_alone() {
    let (got, _) = answers("[\"roll\"]", &["roll", "census"]).await;
    assert_eq!(got[0], "Unknown or incomplete command: roll");
    assert!(!got[1].starts_with("Unknown"), "{}", got[1]);
}
