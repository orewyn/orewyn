//! A regular expression over the names of permissions, as a manifest declares a family with it
//! ([ADR-3536](../../../../../docs/adr/ADR-3536-permissions-by-regular-expression.md)) and as a
//! plugin allows and denies to a player with it
//! ([ADR-3537](../../../../../docs/adr/ADR-3537-allow-and-deny-by-regular-expression.md)).

use regex::bytes::{Regex, RegexBuilder};
use regex_syntax::hir::{Hir, HirKind};

/// The longest expression, and the longest name that one matches, in bytes.
const MAX_TEXT: usize = 256;
/// The most memory of a compiled expression, in bytes.
const MAX_COMPILED: usize = 64 * 1024;

/// A compiled expression, which matches a whole name in linear time.
#[derive(Debug, Clone)]
pub struct Expression {
    /// The literal text that every match starts with.
    pub fixed: String,
    whole: Regex,
}

impl Expression {
    /// Compiles `expression`.
    ///
    /// # Errors
    ///
    /// Says why the expression is refused: it is wrong, or over a limit.
    pub fn new(expression: &str) -> Result<Self, String> {
        let shown = expression.escape_debug().to_string();
        if expression.len() > MAX_TEXT {
            return Err(format!("a permission expression is over {MAX_TEXT} bytes"));
        }
        if !expression.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(format!("the expression `{shown}` is not visible ASCII"));
        }
        let bad = |e: &dyn std::fmt::Display| format!("the expression `{shown}`: {e}");
        // Names are ASCII, so `\d` and `.` are the ASCII ones, which compile small.
        // It is parsed on its own, so that no `)` of it closes the group around it.
        let hir = regex_syntax::ParserBuilder::new()
            .unicode(false)
            .utf8(false)
            .build()
            .parse(expression)
            .map_err(|e| bad(&e))?;
        let whole = RegexBuilder::new(&format!(r"\A(?:{expression})\z"))
            .unicode(false)
            .size_limit(MAX_COMPILED)
            .dfa_size_limit(MAX_COMPILED)
            .build()
            .map_err(|e| bad(&e))?;
        Ok(Self {
            fixed: fixed(&hir),
            whole,
        })
    }

    /// Whether it matches all of `name`, which is visible ASCII of at most 256 bytes.
    #[must_use]
    pub fn matches(&self, name: &str) -> bool {
        name.len() <= MAX_TEXT
            && name.bytes().all(|b| b.is_ascii_graphic())
            && self.whole.is_match(name.as_bytes())
    }
}

/// The literal text that every match starts with.
fn fixed(hir: &Hir) -> String {
    let parts = match hir.kind() {
        HirKind::Concat(parts) => parts.as_slice(),
        _ => std::slice::from_ref(hir),
    };
    let literals = parts
        .iter()
        .skip_while(|p| matches!(p.kind(), HirKind::Look(_)))
        .map_while(|p| match p.kind() {
            HirKind::Literal(l) => Some(&*l.0),
            _ => None,
        });
    let bytes: Vec<u8> = literals.flatten().copied().collect();
    String::from_utf8_lossy(&bytes).into_owned()
}
