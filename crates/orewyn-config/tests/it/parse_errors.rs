//! A file that does not parse is told by its line, never quoted: the line can hold a secret.

use orewyn_config::{Config, add_key, plugin_tree, plugin_values};

const SECRET: &str = "hunter2hunter2";

fn told(why: &str, line: u32) {
    assert!(why.contains(&format!("line {line}, column ")), "{why}");
    assert!(!why.contains("hunter2"), "{why}");
}

fn refused(text: &str) -> String {
    let error = Config::from_toml(text).unwrap_err();
    format!("{error} {error:?}")
}

#[test]
fn a_typo_a_syntax_error_and_a_wrong_type_name_the_line_without_the_secret() {
    for line in [
        format!("pasword = \"{SECRET}\""),
        format!("password = \"{SECRET}"),
        format!("password = {SECRET}"),
        format!("password = \"{SECRET}\" x"),
        format!("enabled = \"{SECRET}\""),
        format!("port = \"{SECRET}, expected {SECRET}\""),
    ] {
        told(&refused(&format!("[rcon]\n{line}\n")), 2);
    }
}

#[test]
fn a_number_where_a_text_belongs_is_not_repeated() {
    let why = refused("[rcon]\npassword = 90125550199\n");
    assert!(why.contains("invalid type: integer, expected"), "{why}");
    assert!(!why.contains("90125550199"), "{why}");
}

#[test]
fn a_file_that_an_upgrade_step_changed_does_not_repeat_a_value() {
    let why = refused(&format!(
        "[worlds]\njob-share = 1\n[rcon]\nenabled = \"{SECRET}\"\n"
    ));
    assert!(why.contains("rcon.enabled"), "{why}");
    assert!(!why.contains("hunter2"), "{why}");
}

#[test]
fn a_plugin_config_is_not_quoted_either() {
    let text = format!("a = 1\ntoken = \"{SECRET}\n");
    told(&plugin_values("config.toml", &text).unwrap_err(), 2);
    told(&plugin_tree("config.toml", &text).unwrap_err(), 2);
    told(&add_key("a.toml", &text, "b", "1", "").unwrap_err(), 2);
    told(
        &add_key("a.toml", "", "b", &format!("\"{SECRET}"), "").unwrap_err(),
        1,
    );
    let number = plugin_tree("config.toml", "a = 1\npin = 99999999999999999999\n").unwrap_err();
    assert!(number.contains("line 2"), "{number}");
    assert!(!number.contains("9999"), "{number}");
}
