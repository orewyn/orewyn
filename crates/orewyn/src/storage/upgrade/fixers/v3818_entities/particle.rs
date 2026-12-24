//! A particle written as a command string, such as `block stone[axis=y]`, as a compound.

use std::str::FromStr;

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, ensure_namespaced, list, text_tag};

/// The particle that `description` names. Options that do not parse are left out.
pub(super) fn unflatten(description: &str) -> Nbt {
    let (id, options) = match description.split_once(' ') {
        Some((id, options)) => (id, Some(options)),
        None => (description, None),
    };
    let id = ensure_namespaced(id);
    let mut out = NbtCompound::new().with("type", text_tag(id.clone()));
    if let Some(options) = options {
        for (key, value) in read(&id, options).unwrap_or_default() {
            out.insert(key, value);
        }
    }
    Nbt::Compound(out)
}

type Entries = Vec<(&'static str, Nbt)>;

fn read(id: &str, options: &str) -> Option<Entries> {
    let s = &mut &*options;
    Some(match id {
        "minecraft:item" => {
            let id = options.split_once('{').map_or(options, |(id, _)| id);
            let stack = compound([("Count", Nbt::Int(1)), ("id", text_tag(id))]);
            vec![("item", stack)]
        }
        "minecraft:block"
        | "minecraft:block_marker"
        | "minecraft:falling_dust"
        | "minecraft:dust_pillar" => vec![("block_state", block_state(options))],
        "minecraft:dust" => {
            let color = vector(s)?;
            let scale = after_space(s)?;
            vec![("color", color), ("scale", Nbt::Float(scale))]
        }
        "minecraft:dust_color_transition" => {
            let from = vector(s)?;
            let scale = after_space(s)?;
            *s = s.strip_prefix(' ')?;
            let to = vector(s)?;
            vec![
                ("from_color", from),
                ("to_color", to),
                ("scale", Nbt::Float(scale)),
            ]
        }
        "minecraft:sculk_charge" => vec![("roll", Nbt::Float(number(s)?))],
        "minecraft:vibration" => vibration(s)?,
        "minecraft:shriek" => vec![("delay", Nbt::Int(number(s)?))],
        _ => Vec::new(),
    })
}

/// A number as Brigadier reads it: digits, `.` and `-`.
fn number<T: FromStr>(s: &mut &str) -> Option<T> {
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(s.len());
    let (head, rest) = s.split_at_checked(end)?;
    *s = rest;
    head.parse().ok()
}

fn after_space<T: FromStr>(s: &mut &str) -> Option<T> {
    *s = s.strip_prefix(' ')?;
    number(s)
}

fn vector(s: &mut &str) -> Option<Nbt> {
    let x = number(s)?;
    let y = after_space(s)?;
    let z = after_space(s)?;
    Some(list([x, y, z].map(Nbt::Float).to_vec()))
}

fn vibration(s: &mut &str) -> Option<Entries> {
    #[expect(clippy::cast_possible_truncation, reason = "as Java's casts")]
    let floor = |v: f64| f64::from(v as f32).floor() as i32;
    let x = floor(number(s)?);
    let y = floor(after_space(s)?);
    let z = floor(after_space(s)?);
    let ticks = after_space(s)?;
    let destination = compound([
        ("type", text_tag("minecraft:block")),
        ("pos", Nbt::IntArray(vec![x, y, z])),
    ]);
    Some(vec![
        ("destination", destination),
        ("arrival_in_ticks", Nbt::Int(ticks)),
    ])
}

fn block_state(options: &str) -> Nbt {
    let start = options.find('[').unwrap_or(options.len());
    let (name, rest) = options.split_at_checked(start).unwrap_or((options, ""));
    let mut out = NbtCompound::new().with("Name", text_tag(ensure_namespaced(name)));
    if let Some(properties) = rest.strip_prefix('[').and_then(properties)
        && properties.iter().next().is_some()
    {
        out.insert("Properties", Nbt::Compound(properties));
    }
    Nbt::Compound(out)
}

/// `key=value,...]`; `None` if it does not end in `]`.
fn properties(mut s: &str) -> Option<NbtCompound> {
    let mut out = NbtCompound::new();
    loop {
        s = s.trim_start();
        if s.is_empty() || s.starts_with(']') {
            break;
        }
        let key = word(&mut s)?;
        s = s.trim_start().strip_prefix('=')?.trim_start();
        let value = word(&mut s)?;
        out.insert(key, text_tag(value));
        s = s.trim_start();
        match s.strip_prefix(',') {
            Some(rest) => s = rest,
            None => break,
        }
    }
    s.starts_with(']').then_some(out)
}

/// A quoted or unquoted string.
fn word<'a>(s: &mut &'a str) -> Option<&'a str> {
    if let Some(quote) = s.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        let (word, rest) = s.strip_prefix(quote)?.split_once(quote)?;
        *s = rest;
        return Some(word);
    }
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || "_-.+".contains(c)))
        .unwrap_or(s.len());
    let (word, rest) = s.split_at_checked(end)?;
    *s = rest;
    Some(word)
}
