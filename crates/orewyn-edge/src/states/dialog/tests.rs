use super::*;
use crate::model::{DialogButton, DialogKind, MenuId, Text};
use crate::protocol::{Identifier, LengthPrefixed, OptionalNbt};

fn view() -> DialogView {
    let input = |key: &str, kind| DialogInput {
        key: key.to_owned(),
        label: Text::plain(key),
        kind,
    };
    DialogView {
        seq: 7,
        inline: Vec::new(),
        shown: Some(Dialog {
            id: MenuId {
                plugin: "test:form".to_owned(),
                number: 3,
            },
            title: Text::plain("Form"),
            external_title: None,
            body: Vec::new(),
            escape: true,
            pause: true,
            after: AfterAction::Close,
            inputs: vec![
                input(
                    "name",
                    InputKind::Text {
                        initial: String::new(),
                        max_length: 4,
                        multiline: None,
                    },
                ),
                input(
                    "size",
                    InputKind::Number {
                        start: 1.0,
                        end: 5.0,
                        step: None,
                        initial: 1.0,
                    },
                ),
            ],
            kind: DialogKind::Notice(DialogButton {
                label: Text::plain("Ok"),
                tooltip: None,
                action: ButtonAction::Answer,
            }),
        }),
    }
}

fn click(seq: i32, button: i32, name: &str, size: f32) -> CustomClickAction {
    let payload = NbtCompound::new()
        .with(SEQ, Nbt::Int(seq))
        .with(NODE, Nbt::Int(0))
        .with(BUTTON, Nbt::Int(button))
        .with("name", Nbt::String(name.to_owned()))
        .with("size", Nbt::Float(size));
    CustomClickAction {
        id: Identifier::new(CLICK).expect("an identifier"),
        payload: LengthPrefixed(OptionalNbt(Some(Nbt::Compound(payload)))),
    }
}

#[test]
fn an_answer_is_taken_once() {
    let mut view = view();
    let answer = view.answered(&click(7, 0, "Ann", 2.0)).expect("an answer");
    assert_eq!(answer.dialog.number, 3);
    assert_eq!(
        answer.values,
        [
            ("name".to_owned(), DialogValue::Text("Ann".to_owned())),
            ("size".to_owned(), DialogValue::Number(2.0)),
        ]
    );
    assert_eq!(view.answered(&click(7, 0, "Ann", 2.0)), None);
}

#[test]
fn an_answer_that_does_not_fit_the_shown_dialog_is_dropped() {
    let mut view = view();
    for bad in [
        click(6, 0, "Ann", 2.0),
        click(7, 1, "Ann", 2.0),
        click(7, -1, "Ann", 2.0),
        click(7, 0, "Annie", 2.0),
        click(7, 0, "Ann", 6.0),
        click(7, 0, "Ann", f32::NAN),
    ] {
        assert_eq!(view.answered(&bad), None, "{bad:?}");
    }
    let mut other = click(7, 0, "Ann", 2.0);
    other.id = Identifier::new("minecraft:other").expect("an identifier");
    assert_eq!(view.answered(&other), None);
    // None of them used the dialog up.
    assert!(view.answered(&click(7, 0, "Ann", 2.0)).is_some());
}

#[test]
fn a_dialog_that_stays_open_answers_again() {
    let mut view = view();
    if let Some(dialog) = view.shown.as_mut() {
        dialog.after = AfterAction::Wait;
    }
    assert!(view.answered(&click(7, 0, "Ann", 2.0)).is_some());
    assert!(view.answered(&click(7, 0, "Bea", 3.0)).is_some());
}
