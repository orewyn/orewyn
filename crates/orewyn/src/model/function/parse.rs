//! The lines of a `.mcfunction` file and the `$(name)` of its macros, as vanilla reads them.

use super::{Function, FunctionLine, MAX_LINE};
use crate::wire::nbt::{Nbt, NbtCompound, snbt};

/// Why a file is no function.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {why}")]
pub struct FunctionError {
    /// Counted from 1.
    pub line: usize,
    /// What is wrong.
    pub why: String,
}

/// The lines of a file: comments and empty lines are left out, a line that ends in `\`
/// goes on with the next, and a line that starts with `$` is a macro.
///
/// # Errors
///
/// A line starts with `/`, a macro has no or a broken `$(name)`, or the file ends in `\`.
pub fn parse_function(text: &str) -> Result<Function, FunctionError> {
    let mut lines = Vec::new();
    let mut joined = String::new();
    let mut last = 0;
    for (at, raw) in text.lines().enumerate() {
        last = at + 1;
        let trimmed = raw.trim();
        let fail = |why: &str| FunctionError {
            line: at + 1,
            why: why.to_owned(),
        };
        if let Some(head) = trimmed.strip_suffix('\\') {
            joined.push_str(head);
            if joined.len() > MAX_LINE {
                return Err(fail("the line is too long"));
            }
            continue;
        }
        joined.push_str(trimmed);
        let line = std::mem::take(&mut joined);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.len() > MAX_LINE {
            return Err(fail("the line is too long"));
        }
        if line.starts_with('/') {
            return Err(fail("a command in a function has no `/`"));
        }
        lines.push(match line.strip_prefix('$') {
            Some(body) => {
                let names = names(body).map_err(|why| fail(&why))?;
                FunctionLine::Macro(body.to_owned(), names)
            }
            None => FunctionLine::Command(line),
        });
    }
    if joined.is_empty() {
        Ok(Function { lines })
    } else {
        Err(FunctionError {
            line: last,
            why: "the file ends in a line that goes on".to_owned(),
        })
    }
}

/// The text before each `$(name)` with the name, then the rest.
type Pieces<'a> = (Vec<(&'a str, &'a str)>, &'a str);

/// The pieces of a macro.
fn pieces(mut body: &str) -> Result<Pieces<'_>, String> {
    let mut out = Vec::new();
    while let Some((head, tail)) = body.split_once("$(") {
        let (name, rest) = tail.split_once(')').ok_or("a `$(` is not closed")?;
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(format!("`{name}` is no argument name"));
        }
        out.push((head, name));
        body = rest;
    }
    Ok((out, body))
}

fn names(body: &str) -> Result<Vec<String>, String> {
    let (found, _) = pieces(body)?;
    if found.is_empty() {
        return Err("a macro line needs a `$(name)`".to_owned());
    }
    Ok(found.iter().map(|(_, name)| (*name).to_owned()).collect())
}

/// A value as vanilla writes it into a macro: a string as it is, a number without its type.
fn shown(value: &Nbt) -> String {
    match value {
        Nbt::Byte(v) => v.to_string(),
        Nbt::Short(v) => v.to_string(),
        Nbt::Long(v) => v.to_string(),
        Nbt::Float(v) => v.to_string(),
        Nbt::Double(v) => v.to_string(),
        Nbt::String(s) => s.clone(),
        other => snbt::write(other),
    }
}

/// A macro line with its arguments filled in.
pub(super) fn substitute(id: &str, body: &str, arguments: &NbtCompound) -> Result<String, String> {
    let (found, rest) = pieces(body)?;
    let mut out = String::new();
    for (head, name) in found {
        let value = arguments
            .get(name)
            .ok_or_else(|| format!("Missing argument {name} to function {id}"))?;
        out.push_str(head);
        out.push_str(&shown(value));
        // Arguments that hold arguments could double a line with every call.
        if out.len() > MAX_LINE {
            return Err(format!("A line of function {id} grows too long"));
        }
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_go_and_broken_lines_join() {
        let read = parse_function("# c\n\nsay a \\\n  b\n$say $(x)!\n");
        let lines = read.map(|f| f.lines);
        let expected = vec![
            FunctionLine::Command("say a b".to_owned()),
            FunctionLine::Macro("say $(x)!".to_owned(), vec!["x".to_owned()]),
        ];
        assert_eq!(lines, Ok(expected));
    }

    #[test]
    fn a_broken_file_names_its_line() {
        for (text, line) in [
            ("say a\n/say b", 2),
            ("$say plain", 1),
            ("$say $(a b)", 1),
            ("$say $(a", 1),
            ("say a \\", 1),
        ] {
            assert_eq!(
                parse_function(text).map_err(|e| e.line),
                Err(line),
                "{text}"
            );
        }
    }

    #[test]
    fn numbers_lose_their_type_as_in_vanilla() {
        let arguments = snbt::parse("{a:1.0f,b:100000000000.0d,c:[1,2],d:{e:1b},f:\"x y\",g:3L}");
        let line = "$(a) $(b) $(c) $(d) $(f) $(g)";
        let got = arguments.map(|a| substitute("t:m", line, &a));
        assert_eq!(got, Ok(Ok("1 100000000000 [1,2] {e:1b} x y 3".to_owned())));
    }
}
