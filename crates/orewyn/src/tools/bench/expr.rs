//! Count expressions: `size`, integers, `+` and `*`, with `*` first.

use crate::tools::bench::error::BenchError;

/// A parsed expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// A number.
    Num(u64),
    /// The size of the run.
    Size,
    /// A sum.
    Add(Box<Expr>, Box<Expr>),
    /// A product.
    Mul(Box<Expr>, Box<Expr>),
}

impl Expr {
    /// Parses `text`.
    ///
    /// # Errors
    ///
    /// Fails on anything other than `size`, integers, `+` and `*`.
    pub fn parse(text: &str) -> Result<Self, BenchError> {
        let bad = |why: &str| BenchError::Expr(format!("{text:?}: {why}"));
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let mut sum: Option<Expr> = None;
        for term in tokens.split(|t| *t == "+") {
            let mut product: Option<Expr> = None;
            let mut want_atom = true;
            for t in term {
                if want_atom {
                    let atom = match *t {
                        "size" => Self::Size,
                        n => Self::Num(n.parse().map_err(|_| bad("not a number or `size`"))?),
                    };
                    product = Some(match product {
                        None => atom,
                        Some(p) => Self::Mul(Box::new(p), Box::new(atom)),
                    });
                } else if *t != "*" {
                    return Err(bad("expected `*` or `+`"));
                }
                want_atom = !want_atom;
            }
            if want_atom {
                return Err(bad("a term is empty or ends with `*`"));
            }
            let term = product.ok_or_else(|| bad("empty"))?;
            sum = Some(match sum {
                None => term,
                Some(s) => Self::Add(Box::new(s), Box::new(term)),
            });
        }
        sum.ok_or_else(|| bad("empty"))
    }

    /// The value for `size`, saturating.
    #[must_use]
    pub fn eval(&self, size: u64) -> u64 {
        match self {
            Self::Num(n) => *n,
            Self::Size => size,
            Self::Add(a, b) => a.eval(size).saturating_add(b.eval(size)),
            Self::Mul(a, b) => a.eval(size).saturating_mul(b.eval(size)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_with_the_usual_precedence() {
        let e = Expr::parse("size * 2 + 3").unwrap();
        assert_eq!(e.eval(10), 23);
        assert_eq!(Expr::parse("1 + size * size").unwrap().eval(4), 17);
        assert_eq!(Expr::parse("32").unwrap().eval(9), 32);
    }

    #[test]
    fn refuses_anything_else() {
        for bad in ["", "size -", "2 +", "* 2", "size size", "size / 2", "x"] {
            assert!(Expr::parse(bad).is_err(), "{bad}");
        }
    }
}
