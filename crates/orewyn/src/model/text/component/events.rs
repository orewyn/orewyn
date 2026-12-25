//! The `click_event` and `hover_event` of a component.

use super::{Inherited, read, string};
use crate::model::text::{Click, Hover, KnownItem, Text, wire};
use crate::wire::Nbt;

pub(super) fn click(event: &Nbt) -> Result<Click, String> {
    let c = event.as_compound().ok_or("`click_event` is a compound")?;
    let text = |key| string(c, key).map(str::as_bytes);
    Ok(match string(c, "action")? {
        "run_command" => Click::Run(wire::chat_string(text("command")?)?),
        "suggest_command" => Click::Suggest(wire::chat_string(text("command")?)?),
        "open_url" => Click::Url(wire::url(text("url")?)?),
        "copy_to_clipboard" => Click::Copy(string(c, "value")?.to_owned()),
        other => return Err(format!("The click action `{other}` is not read yet")),
    })
}

pub(super) fn hover(event: &Nbt, known: KnownItem<'_>, depth: u8) -> Result<Hover, String> {
    let c = event.as_compound().ok_or("`hover_event` is a compound")?;
    Ok(match string(c, "action")? {
        "show_text" => {
            let value = c.get("value").ok_or("`show_text` needs a `value`")?;
            let mut spans = Vec::new();
            read(value, &Inherited::default(), known, depth + 1, &mut spans)?;
            Hover::Text(Text { spans })
        }
        "show_item" => {
            let count = match c.get("count") {
                None => 1,
                Some(Nbt::Byte(n)) => i32::from(*n),
                Some(Nbt::Int(n)) => *n,
                Some(_) => return Err("`count` is a whole number".to_owned()),
            };
            let count = u8::try_from(count).map_err(|_| "Too many items to show")?;
            wire::item(&[&[count], string(c, "id")?.as_bytes()].concat(), known)?
        }
        other => return Err(format!("The hover action `{other}` is not read yet")),
    })
}
