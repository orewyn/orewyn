//! Numbers that can depend on the size.

use serde::{Deserialize, Serialize};

use crate::tools::bench::error::BenchError;
use crate::tools::bench::expr::Expr;

/// A number or an expression of `size`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Count {
    /// A fixed number.
    Num(u64),
    /// An expression of `size`.
    Text(String),
}

impl Count {
    /// Parses the expression.
    ///
    /// # Errors
    ///
    /// Fails on a bad expression.
    pub fn expr(&self) -> Result<Expr, BenchError> {
        match self {
            Self::Num(n) => Ok(Expr::Num(*n)),
            Self::Text(t) => Expr::parse(t),
        }
    }

    /// The value for `size`; a bad expression counts as 0 (the loader has
    /// refused those).
    #[must_use]
    pub fn eval(&self, size: u64) -> u64 {
        self.expr().map_or(0, |e| e.eval(size))
    }
}
