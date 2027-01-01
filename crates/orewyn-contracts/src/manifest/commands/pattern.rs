//! One entry of the `[named-permission-patterns]` table: a family of permissions, said by a
//! regular expression
//! ([ADR-3536](../../../../../../docs/adr/ADR-3536-permissions-by-regular-expression.md)).

use std::collections::BTreeMap;

use regex::bytes::{Regex, RegexBuilder};
use regex_syntax::hir::{Hir, HirKind};

use super::{NamedPermission, invalid, permissions::vendor};
use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;

/// The longest expression, and the longest name that one matches, in bytes.
const MAX_TEXT: usize = 256;
/// The most memory of a compiled expression, in bytes.
const MAX_COMPILED: usize = 64 * 1024;

/// The permissions that a regular expression matches, which is never expanded into names.
#[derive(Debug, Clone)]
pub struct PermissionPattern {
    /// The expression, as the manifest has it.
    pub expression: String,
    /// The text that every name of the family starts with, up to its last `:` or `.`.
    pub prefix: String,
    /// The level and the description of every name of the family.
    pub declared: NamedPermission,
    whole: Regex,
}

impl PartialEq for PermissionPattern {
    fn eq(&self, other: &Self) -> bool {
        (&self.expression, &self.declared) == (&other.expression, &other.declared)
    }
}

impl Eq for PermissionPattern {}

impl PermissionPattern {
    /// Whether `name` is a permission of the family: the expression matches all of it, in
    /// linear time.
    #[must_use]
    pub fn matches(&self, name: &str) -> bool {
        name.len() <= MAX_TEXT
            && name.starts_with(&self.prefix)
            && name.bytes().all(|b| b.is_ascii_graphic() && b != b'*')
            && self.whole.is_match(name.as_bytes())
    }

    /// Compiles the expression of a plugin of `vendor`, or says why it is refused.
    fn new(vendor: &str, expression: String, declared: NamedPermission) -> Result<Self, String> {
        let shown = expression.escape_debug().to_string();
        if expression.len() > MAX_TEXT {
            return Err(format!("a permission expression is over {MAX_TEXT} bytes"));
        }
        if !expression.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(format!("the expression `{shown}` is not visible ASCII"));
        }
        let bad = |e: &dyn std::fmt::Display| format!("the expression `{shown}`: {e}");
        // Names are ASCII, so `\d` and `.` are the ASCII ones, which compile small.
        let hir = regex_syntax::ParserBuilder::new()
            .unicode(false)
            .utf8(false)
            .build()
            .parse(&expression)
            .map_err(|e| bad(&e))?;
        let mut prefix = fixed(&hir);
        prefix.truncate(prefix.rfind([':', '.']).map_or(0, |at| at + 1));
        if !prefix.starts_with(&format!("{vendor}:")) {
            return Err(format!(
                "the expression `{shown}` must start with the fixed text `{vendor}:`"
            ));
        }
        let whole = RegexBuilder::new(&format!(r"\A(?:{expression})\z"))
            .unicode(false)
            .size_limit(MAX_COMPILED)
            .dfa_size_limit(MAX_COMPILED)
            .build()
            .map_err(|e| bad(&e))?;
        Ok(Self {
            expression,
            prefix,
            declared,
            whole,
        })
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

/// Reads the `[named-permission-patterns]` table of one plugin.
pub(in crate::manifest) fn patterns(
    id: &PluginId,
    table: BTreeMap<String, NamedPermission>,
) -> Result<BTreeMap<String, PermissionPattern>, ManifestError> {
    let vendor = vendor(id);
    let mut out: BTreeMap<String, PermissionPattern> = BTreeMap::new();
    for (expression, declared) in table {
        let pattern = PermissionPattern::new(&vendor, expression.clone(), declared)
            .map_err(|reason| invalid(id, reason))?;
        let overlaps = |o: &&PermissionPattern| {
            o.prefix.starts_with(&pattern.prefix) || pattern.prefix.starts_with(&o.prefix)
        };
        if let Some(other) = out.values().find(overlaps) {
            return Err(invalid(
                id,
                format!(
                    "the expressions `{}` and `{}` start with the same fixed text; write them as one with `|`",
                    other.expression, pattern.expression
                ),
            ));
        }
        out.insert(expression, pattern);
    }
    Ok(out)
}
