//! The type expression parser.

use anyhow::{Context, Result, bail};

use super::{Prim, Ty};

pub(super) struct Parser<'a> {
    pub s: &'a [u8],
    pub i: usize,
}

impl Parser<'_> {
    pub fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }

    fn word(&mut self) -> Result<String> {
        self.ws();
        let start = self.i;
        while self
            .s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            self.i += 1;
        }
        if start == self.i {
            bail!("expected a name at {start}");
        }
        Ok(String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, c: u8) -> Result<()> {
        if !self.eat(c) {
            bail!("expected {:?} at {}", c as char, self.i);
        }
        Ok(())
    }

    fn number(&mut self) -> Result<usize> {
        let w = self.word()?;
        w.replace('_', "")
            .parse()
            .with_context(|| format!("expected a number, got {w}"))
    }

    pub fn ty(&mut self) -> Result<Ty> {
        let name = self.word()?;
        if let Some(p) = Prim::parse(&name) {
            return Ok(Ty::Prim(p));
        }
        if name == "id_set" {
            return Ok(Ty::IdSet);
        }
        if name == "flags" {
            return Ok(Ty::Flags);
        }
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Ok(Ty::Named(name));
        }
        self.expect(b'(')?;
        let ty = match name.as_str() {
            "string" => Ty::String(self.number()?),
            "json" => Ty::Json(self.number()?),
            "bytes" => Ty::Bytes(self.number()?),
            "rest" => Ty::Rest(self.number()?),
            "fixed_bitset" => Ty::FixedBitSet(self.number()?),
            "flag" => Ty::Flag(mask(self.number()?)?),
            "if_flag" => {
                let t = self.ty()?;
                self.expect(b',')?;
                Ty::IfFlag(Box::new(t), mask(self.number()?)?)
            }
            "option" => Ty::Option(Box::new(self.ty()?)),
            "box" => Ty::Boxed(Box::new(self.ty()?)),
            "id_or" => Ty::IdOr(Box::new(self.ty()?)),
            "delimited" => Ty::Delimited(Box::new(self.ty()?)),
            "array" => {
                let t = self.ty()?;
                let n = if self.eat(b',') {
                    self.number()?
                } else {
                    1_048_576
                };
                Ty::Array(Box::new(t), n)
            }
            "fixed" => {
                let t = self.ty()?;
                self.expect(b',')?;
                Ty::Fixed(Box::new(t), self.number()?)
            }
            "length_prefixed" => {
                let t = self.ty()?;
                self.expect(b',')?;
                Ty::LengthPrefixed(Box::new(t), self.number()?)
            }
            "or" | "patch" => {
                let a = self.ty()?;
                self.expect(b',')?;
                let b = self.ty()?;
                if name == "or" {
                    Ty::Either(Box::new(a), Box::new(b))
                } else {
                    Ty::Patch(Box::new(a), Box::new(b))
                }
            }
            other => bail!("unknown type constructor {other}"),
        };
        self.expect(b')')?;
        Ok(ty)
    }
}

/// A flag mask: some bits of one byte.
fn mask(n: usize) -> Result<u64> {
    if n == 0 || n > 0xff {
        bail!("flag mask {n} is not within one byte");
    }
    Ok(u64::try_from(n)?)
}
