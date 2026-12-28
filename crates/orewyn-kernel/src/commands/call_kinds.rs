//! The kinds that vanilla's commands take besides words, numbers and targets.

use crate::model::command::{ArgKind, bounds_of, snbt_value};

use super::Source;
use super::block_arg::full_id;
use crate::kernel::events::wire::CommandValue;
use crate::kernel::tick::State;

/// A namespaced ID, with `#` before it when a tag is allowed.
pub(super) fn id(text: &str, tag: bool) -> Option<String> {
    let name = text.strip_prefix('#').filter(|_| tag).unwrap_or(text);
    let full = full_id(name);
    let (space, path) = full.split_once(':')?;
    let ok = |s: &str, slash: bool| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"_-.".contains(&b)
                    || slash && b == b'/'
            })
    };
    let tagged = name.len() < text.len();
    let shown = if tagged {
        format!("#{full}")
    } else {
        full.clone()
    };
    (ok(space, false) && ok(path, true)).then_some(shown)
}

/// A word, or what stands between quotes, with `\` before a quote or itself.
pub(super) fn unquote(text: &str) -> Option<String> {
    let Some(quote) = text.chars().next().filter(|c| *c == '"' || *c == '\'') else {
        return Some(text.to_owned());
    };
    let inside = text.get(1..)?.strip_suffix(quote)?;
    let mut out = String::new();
    let mut chars = inside.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next().filter(|n| *n == quote || *n == '\\')?),
            c if c == quote => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

impl State {
    /// The kinds of the vanilla commands that are not plain words.
    pub(super) fn typed_value(
        &self,
        by: &Source,
        kind: &ArgKind,
        text: &str,
    ) -> Result<CommandValue, String> {
        let not = |what: &str| format!("Not {what}: {text}");
        Ok(match kind {
            ArgKind::Rotation => {
                CommandValue::Rotation(Self::rotation(by, text).ok_or_else(|| not("a rotation"))?)
            }
            ArgKind::Angle => CommandValue::Decimal(f64::from(
                Self::rotation(by, &format!("{text} 0")).ok_or_else(|| not("an angle"))?[0],
            )),
            ArgKind::Vec2 | ArgKind::ColumnPos => {
                let center = matches!(kind, ArgKind::Vec2);
                let (x, z) = text.split_once(' ').ok_or_else(|| not("a position"))?;
                let at = self.vec3(by, &format!("{x} ~ {z}"), center);
                let [x, _, z] = at.ok_or_else(|| not("a position"))?;
                CommandValue::Pair(if center {
                    [x, z]
                } else {
                    [x.floor(), z.floor()]
                })
            }
            ArgKind::IntRange => {
                let (min, max) = bounds_of::<i32>(text).ok_or_else(|| not("a range"))?;
                CommandValue::Range(min.map(f64::from), max.map(f64::from))
            }
            ArgKind::FloatRange => {
                let (min, max) = bounds_of::<f64>(text).ok_or_else(|| not("a range"))?;
                CommandValue::Range(min, max)
            }
            ArgKind::Swizzle
                if text.chars().all(|c| "xyz".contains(c))
                    && (1..=3).contains(&text.len())
                    && ['x', 'y', 'z'].iter().all(|a| text.matches(*a).count() < 2) =>
            {
                CommandValue::Text(text.to_owned())
            }
            ArgKind::Swizzle => return Err(not("axes")),
            ArgKind::Id | ArgKind::Resource(_) | ArgKind::ResourceOrTag(_) => {
                let tag = matches!(kind, ArgKind::ResourceOrTag(_));
                CommandValue::Text(id(text, tag).ok_or_else(|| not("an ID"))?)
            }
            ArgKind::Quoted => CommandValue::Text(unquote(text).ok_or_else(|| not("a string"))?),
            ArgKind::Component | ArgKind::Nbt | ArgKind::NbtTag => {
                if snbt_value(text).is_none() {
                    return Err(not("SNBT"));
                }
                CommandValue::Text(text.to_owned())
            }
            ArgKind::Uuid => {
                let uuid = uuid::Uuid::try_parse(text).map_err(|_| not("a UUID"))?;
                CommandValue::Text(uuid.to_string())
            }
            ArgKind::Message => CommandValue::Text(self.message(by, text)?),
            _ => CommandValue::Text(text.to_owned()),
        })
    }
}
