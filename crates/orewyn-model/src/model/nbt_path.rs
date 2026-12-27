//! Vanilla's NBT paths, such as `Inventory[{Slot:0b}].components."minecraft:damage"`, as far
//! as reading with one goes.

use crate::wire::{Nbt, NbtCompound, snbt};

/// A path into a compound.
#[derive(Debug, Clone, PartialEq)]
pub struct NbtPath(Vec<Node>);

#[derive(Debug, Clone, PartialEq)]
enum Node {
    /// `{..}` at the start: the root, if it holds the pattern.
    Root(NbtCompound),
    /// `name`, or `name{..}` for one that holds the pattern.
    Child(String, Option<NbtCompound>),
    /// `[]`
    All,
    /// `[0]`, or from the end with a negative number.
    Index(i32),
    /// `[{..}]`
    Matching(NbtCompound),
}

impl NbtPath {
    /// The path that the whole of `text` is; `None` if it is none.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut rest = text;
        let mut nodes = Vec::new();
        while !rest.is_empty() {
            nodes.push(node(&mut rest, nodes.is_empty())?);
            match rest.chars().next() {
                None | Some('[' | '{') => {}
                Some('.') => {
                    rest = &rest[1..];
                    // A dot has a node after it.
                    if rest.is_empty() {
                        return None;
                    }
                }
                Some(_) => return None,
            }
        }
        (!nodes.is_empty()).then_some(Self(nodes))
    }

    /// The tags that the path leads to from `root`.
    #[must_use]
    pub fn get(&self, root: &NbtCompound) -> Vec<Nbt> {
        let mut found = vec![Nbt::Compound(root.clone())];
        for node in &self.0 {
            found = found.into_iter().flat_map(|tag| node.get(tag)).collect();
        }
        found
    }
}

impl Node {
    fn get(&self, tag: Nbt) -> Vec<Nbt> {
        match self {
            Self::Root(want) => one(tag.as_compound().is_some_and(|c| c.holds(want)), tag),
            Self::Child(name, want) => {
                let child = tag.as_compound().and_then(|c| c.get(name));
                let held = |child: &&Nbt| {
                    want.as_ref()
                        .is_none_or(|w| child.as_compound().is_some_and(|c| c.holds(w)))
                };
                child.filter(held).cloned().into_iter().collect()
            }
            Self::All => elements(tag),
            Self::Index(index) => {
                let mut items = elements(tag);
                let at = if *index < 0 {
                    i64::try_from(items.len()).unwrap_or(i64::MAX) + i64::from(*index)
                } else {
                    i64::from(*index)
                };
                let at = usize::try_from(at).ok().filter(|&at| at < items.len());
                at.map(|at| items.swap_remove(at)).into_iter().collect()
            }
            Self::Matching(want) => {
                let Nbt::List(list) = tag else {
                    return Vec::new();
                };
                let held = |i: &&Nbt| i.as_compound().is_some_and(|c| c.holds(want));
                list.items().iter().filter(held).cloned().collect()
            }
        }
    }
}

fn one(keep: bool, tag: Nbt) -> Vec<Nbt> {
    keep.then_some(tag).into_iter().collect()
}

/// What a list or an array holds.
fn elements(tag: Nbt) -> Vec<Nbt> {
    match tag {
        Nbt::List(list) => list.items().to_vec(),
        Nbt::ByteArray(a) => a.into_iter().map(Nbt::Byte).collect(),
        Nbt::IntArray(a) => a.into_iter().map(Nbt::Int).collect(),
        Nbt::LongArray(a) => a.into_iter().map(Nbt::Long).collect(),
        _ => Vec::new(),
    }
}

/// Takes the node that `rest` starts with.
fn node(rest: &mut &str, first: bool) -> Option<Node> {
    match rest.chars().next()? {
        '{' if first => compound(rest).map(Node::Root),
        '[' => {
            *rest = &rest[1..];
            let node = match rest.chars().next()? {
                '{' => Node::Matching(compound(rest)?),
                ']' => Node::All,
                _ => {
                    let end = rest.find(']')?;
                    let index = rest[..end].parse().ok()?;
                    *rest = &rest[end..];
                    Node::Index(index)
                }
            };
            *rest = rest.strip_prefix(']')?;
            Some(node)
        }
        _ => {
            let name = name(rest)?;
            let want = match rest.starts_with('{') {
                true => Some(compound(rest)?),
                false => None,
            };
            Some(Node::Child(name, want))
        }
    }
}

fn compound(rest: &mut &str) -> Option<NbtCompound> {
    let (compound, after) = snbt::parse_start(rest).ok()?;
    *rest = after;
    Some(compound)
}

/// A name, bare or in quotes.
fn name(rest: &mut &str) -> Option<String> {
    let Some(quote @ ('"' | '\'')) = rest.chars().next() else {
        let end = rest.find([' ', '"', '\'', '[', ']', '.', '{', '}']);
        let (name, after) = rest.split_at(end.unwrap_or(rest.len()));
        *rest = after;
        return (!name.is_empty()).then(|| name.to_owned());
    };
    let mut name = String::new();
    let mut chars = rest[1..].chars();
    loop {
        match chars.next()? {
            '\\' => name.push(chars.next().filter(|&c| c == quote || c == '\\')?),
            c if c == quote => break,
            c => name.push(c),
        }
    }
    *rest = chars.as_str();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;

    fn get(path: &str) -> Vec<String> {
        let root = snbt::parse(
            r#"{Health:20.0f,"a b":1,Items:[{Slot:0b,id:"x"},{Slot:1b,id:"y"}],Pos:[I;1,2,3]}"#,
        );
        let found = NbtPath::parse(path).unwrap().get(&root.unwrap());
        found.iter().map(snbt::write).collect()
    }

    #[test]
    fn a_path_leads_to_what_it_names() {
        assert_eq!(get("Health"), ["20.0f"]);
        assert_eq!(get("\"a b\""), ["1"]);
        assert_eq!(get("Items[].id"), ["\"x\"", "\"y\""]);
        assert_eq!(get("Items[-1].id"), ["\"y\""]);
        assert_eq!(get("Items[{Slot:1b}].id"), ["\"y\""]);
        assert_eq!(get("Pos[0]"), ["1"]);
        assert_eq!(get("{Health:20.0f}.Pos[2]"), ["3"]);
        assert!(get("{Health:1.0f}").is_empty());
        assert!(get("Items[2]").is_empty());
        assert!(get("Missing.deeper").is_empty());
    }

    #[test]
    fn what_is_no_path_is_refused() {
        for text in ["", "a.", ".a", "a b", "a[", "a[x]", "a.{b:1}", "\"a"] {
            assert_eq!(NbtPath::parse(text), None, "{text}");
        }
    }
}
