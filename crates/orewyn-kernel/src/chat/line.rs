//! A chat line: the format with the name and the message in it, and whether
//! it stays the player's.

use crate::model::{ChatForm, ChatLine, ChatMessage, ChatSender, Span, Text};

/// How a chat line looks when no plugin changes it.
pub(super) const FORMAT: &str = "<{name}> {message}";

/// The parts of a format before and after its one `{message}`, with the style
/// of the span that holds it. `None` when the format does not hold it exactly
/// once in one span.
fn split(format: &Text) -> Option<(Text, Span, Text)> {
    let mut found = format.spans.iter().enumerate().flat_map(|(at, span)| {
        let places = span.text.match_indices("{message}");
        places.map(move |(start, _)| (at, start))
    });
    let (at, start) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let (first, rest) = format.spans.split_at(at);
    let (holder, last) = rest.split_first()?;
    let part = |text: &str| Span {
        text: text.to_owned(),
        ..holder.clone()
    };
    let (head, tail) = holder.text.split_at(start);
    let mut before = first.to_vec();
    before.push(part(head));
    let mut after = vec![part(tail.get("{message}".len()..)?)];
    after.extend_from_slice(last);
    let mut style = part("");
    style.extra = None;
    Some((Text { spans: before }, style, Text { spans: after }))
}

/// The line of a player's message. `message` is what the plugins left of it: a
/// replaced text goes out without the player's name on it, so that no client
/// takes it for what they signed.
pub(super) fn line_of(
    player: uuid::Uuid,
    name: &str,
    said: &ChatMessage,
    message: &str,
    format: &Text,
) -> ChatLine {
    let line = render(format, name, message);
    let parts = if message == said.text {
        split(format)
    } else {
        None
    };
    let by = parts.map(|(before, style, after)| {
        let form = if *format == Text::plain(FORMAT) {
            ChatForm::Vanilla {
                name: name.to_owned(),
            }
        } else {
            // The message is not in these parts, so nothing fills it in.
            ChatForm::Custom {
                before: render(&before, name, ""),
                after: render(&after, name, ""),
                style,
            }
        };
        Box::new(ChatSender {
            player,
            message: said.clone(),
            form,
        })
    });
    ChatLine {
        line,
        by,
        command: None,
    }
}

/// Puts the name and the message into a format. Each span is filled in one
/// pass, so a placeholder typed by a player stays as typed, and the player's
/// text takes the style of its span and is never read as markup.
fn render(format: &Text, name: &str, message: &str) -> Text {
    let fill = |span: &Span| {
        let mut out = String::new();
        let mut rest = span.text.as_str();
        while let Some(at) = rest.find('{') {
            let (before, from) = rest.split_at(at);
            out.push_str(before);
            let (value, used) = if from.starts_with("{name}") {
                (name, "{name}".len())
            } else if from.starts_with("{message}") {
                (message, "{message}".len())
            } else {
                ("{", 1)
            };
            out.push_str(value);
            rest = from.get(used..).unwrap_or_default();
        }
        out.push_str(rest);
        Span {
            text: out,
            ..span.clone()
        }
    };
    Text {
        spans: format.spans.iter().map(fill).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_is_put_in_the_format_as_it_is() {
        let line = render(&Text::plain(FORMAT), "Ann", "a {name} <red> b");
        assert_eq!(line.to_plain(), "<Ann> a {name} <red> b");
    }

    #[test]
    fn only_an_unchanged_text_that_shows_once_stays_the_players() {
        let line = |message: &str, format: &str| {
            let said = ChatMessage::plain("hi");
            let player = uuid::Uuid::nil();
            line_of(player, "Ann", &said, message, &Text::plain(format))
        };
        assert!(line("hi", FORMAT).by.is_some());
        assert!(line("hi", "{name}: {message}!").by.is_some());
        assert!(line("ho", FORMAT).by.is_none());
        assert!(line("hi", "{message} {message}").by.is_none());
        assert!(line("hi", "{name} spoke").by.is_none());
    }
}
