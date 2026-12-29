use serde_json::json;

use super::check_dialog;

fn check(dialog: &serde_json::Value) -> Result<(), String> {
    check_dialog(dialog, &|_| Ok(()))
}

#[test]
fn a_dialog_with_every_part_passes() {
    let button = json!({"label": "Go", "tooltip": "There", "width": 100,
        "action": {"type": "dynamic/run_command", "template": "say $(who)"}});
    let dialog = json!({"type": "minecraft:multi_action", "title": {"text": "T", "bold": 1,
            "click_event": {"action": "show_dialog", "dialog": "acme:next"},
            "hover_event": {"action": "show_text", "value": "over"}},
        "pause": 0, "after_action": "none",
        "body": [{"type": "plain_message", "contents": "Hi"},
            {"type": "item", "item": {"id": "minecraft:stick"}, "description": "A stick"}],
        "inputs": [{"type": "text", "key": "who", "label": "Who", "initial": "Ann"},
            {"type": "boolean", "key": "b", "label": "B", "initial": true},
            {"type": "single_option", "key": "o", "label": "O", "options": ["a", {"id": "b"}]},
            {"type": "number_range", "key": "n", "label": "N", "start": 0, "end": 4.5}],
        "actions": [button]});
    assert_eq!(check(&dialog), Ok(()));
}

#[test]
fn a_fault_is_named() {
    for (dialog, why) in [
        (json!({"type": "notice"}), "notice: `title` is missing"),
        (
            json!({"type": "popup", "title": "T"}),
            "Orewyn does not check the type `minecraft:popup`",
        ),
        (
            json!({"type": "notice", "title": "T", "colour": 1}),
            "notice: `colour` is a key that Orewyn does not check",
        ),
        (
            json!({"type": "multi_action", "title": "T", "actions": []}),
            "multi_action: actions: expected a button or more",
        ),
        (
            json!({"type": "notice", "title": "T", "after_action": "none"}),
            "a dialog with `after_action` `none` needs `pause` `false`",
        ),
    ] {
        assert_eq!(check(&dialog), Err(why.to_owned()));
    }
}
