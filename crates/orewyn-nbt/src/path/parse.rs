//! Reads a path from its text.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::node::Node;
use super::{NbtPath, PathError, Reason};
use crate::snbt::{ParseError, parse_start};
use crate::{MAX_DEPTH, NbtCompound};

impl NbtPath {
    /// A path from its text. The empty text is the root path.
    ///
    /// # Errors
    ///
    /// The text is no path, or has more than [`MAX_DEPTH`] steps.
    pub fn parse(text: &str) -> Result<Self, PathError> {
        let mut parser = Parser { text, rest: text };
        let mut nodes = Vec::new();
        while !parser.rest.is_empty() {
            if nodes.len() == MAX_DEPTH {
                return Err(Reason::TooDeep.into());
            }
            nodes.push(parser.node(nodes.is_empty())?);
            if !(parser.rest.is_empty() || parser.rest.starts_with(['[', '{'])) {
                parser.expect('.')?;
                // A dot has a node after it.
                if parser.rest.is_empty() {
                    return Err(parser.error());
                }
            }
        }
        Ok(Self { nodes })
    }
}

struct Parser<'a> {
    text: &'a str,
    rest: &'a str,
}

impl Parser<'_> {
    fn error(&self) -> PathError {
        Reason::Syntax(self.text.len() - self.rest.len()).into()
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.rest.strip_prefix(c);
        if let Some(rest) = found {
            self.rest = rest;
        }
        found.is_some()
    }

    fn expect(&mut self, c: char) -> Result<(), PathError> {
        if self.eat(c) {
            Ok(())
        } else {
            Err(self.error())
        }
    }

    fn node(&mut self, first: bool) -> Result<Node, PathError> {
        if self.eat('[') {
            return self.element();
        }
        if first && self.rest.starts_with('{') {
            return self.compound().map(Node::Root);
        }
        let name = match self.rest.chars().next() {
            Some(quote @ ('"' | '\'')) => self.quoted(quote)?,
            _ => self.bare()?,
        };
        let filter = if self.rest.starts_with('{') {
            Some(self.compound()?)
        } else {
            None
        };
        Ok(Node::Key { name, filter })
    }

    /// What follows a `[`.
    fn element(&mut self) -> Result<Node, PathError> {
        if self.eat(']') {
            return Ok(Node::All);
        }
        let node = if self.rest.starts_with('{') {
            Node::Match(self.compound()?)
        } else {
            let end = self.rest.find(|c: char| c != '-' && !c.is_ascii_digit());
            let (number, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
            let index = number.parse().map_err(|_| self.error())?;
            self.rest = rest;
            Node::Index(index)
        };
        self.expect(']')?;
        Ok(node)
    }

    fn compound(&mut self) -> Result<NbtCompound, PathError> {
        let start = self.text.len() - self.rest.len();
        let (compound, rest) = parse_start(self.rest).map_err(|e| match e {
            ParseError::Syntax(at) => Reason::Syntax(start + at),
            ParseError::TooDeep => Reason::TooDeep,
        })?;
        self.rest = rest;
        Ok(compound)
    }

    fn bare(&mut self) -> Result<String, PathError> {
        let stop = [' ', '"', '\'', '[', ']', '.', '{', '}'];
        let end = self.rest.find(stop).unwrap_or(self.rest.len());
        if end == 0 {
            return Err(self.error());
        }
        let (name, rest) = self.rest.split_at(end);
        self.rest = rest;
        Ok(name.to_owned())
    }

    /// A quoted key, which must not be empty.
    fn quoted(&mut self, quote: char) -> Result<String, PathError> {
        let mut name = String::new();
        let mut chars = self.rest.char_indices().skip(1);
        while let Some((at, c)) = chars.next() {
            if c == quote && !name.is_empty() {
                self.rest = self.rest.split_at(at + 1).1;
                return Ok(name);
            }
            match c {
                '\\' => match chars.next() {
                    Some((_, e)) if e == quote || e == '\\' => name.push(e),
                    _ => break,
                },
                c if c == quote => break,
                c => name.push(c),
            }
        }
        Err(self.error())
    }
}
