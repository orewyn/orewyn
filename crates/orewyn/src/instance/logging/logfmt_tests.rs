//! What a line looks like to a parser and on a terminal.

use tracing_subscriber::layer::SubscriberExt as _;

use super::super::levels::tests::Sink;
use super::*;

fn logged(ansi: bool, log: impl FnOnce()) -> String {
    let sink = Sink::default();
    let to = sink.clone();
    let layer = tracing_subscriber::fmt::layer()
        .event_format(Logfmt)
        .with_ansi(ansi)
        .with_writer(move || to.clone());
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), log);
    let line = sink.text();
    // The time is first and the only part that changes.
    let (time, rest) = line.split_once(' ').unwrap_or_default();
    assert!(time.contains("time") && time.ends_with('Z'), "{line}");
    rest.to_owned()
}

#[test]
fn a_line_has_the_message_and_then_the_attributes() {
    let line = logged(false, || {
        tracing::warn!(
            target: "orewyn::t",
            {
                minecraft.world.id = %"a:b",
                minecraft.operation.dropped = 3,
                exception.message = "no space"
            },
            "not saved"
        );
    });
    assert_eq!(
        line,
        "level=warn target=orewyn::t msg=\"not saved\" minecraft.world.id=a:b minecraft.operation.dropped=3 \
         exception.message=\"no space\"\n"
    );
}

#[test]
fn a_value_cannot_forge_a_line_or_reach_the_terminal() {
    let line = logged(false, || {
        tracing::info!(target: "t", { user.name = "a\nlevel=error \"x\" \\ \u{1b}[31m" }, "m");
    });
    assert_eq!(
        line,
        "level=info target=t msg=m user.name=\"a\\nlevel=error \\\"x\\\" \\\\ \\u001b[31m\"\n"
    );
}

#[test]
fn an_empty_value_is_quoted() {
    let line = logged(
        false,
        || tracing::info!(target: "t", { user.name = "" }, "m"),
    );
    assert_eq!(line, "level=info target=t msg=m user.name=\"\"\n");
}

#[test]
fn colours_paint_the_level_and_the_keys() {
    let line = logged(
        true,
        || tracing::error!(target: "t", { user.name = "a" }, "m"),
    );
    assert_eq!(
        line,
        "\u{1b}[2mlevel\u{1b}[0m=\u{1b}[31merror\u{1b}[0m \u{1b}[2mtarget\u{1b}[0m=t \
         \u{1b}[2mmsg\u{1b}[0m=\u{1b}[1mm\u{1b}[0m \u{1b}[2muser.name\u{1b}[0m=a\n"
    );
}
