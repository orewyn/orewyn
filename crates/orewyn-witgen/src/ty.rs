//! The WIT types that contracts can carry.

use anyhow::{Result, bail};
use wit_parser::{Resolve, Type, TypeDefKind, TypeOwner};

/// A WIT type that a contract can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// No value.
    Unit,
    /// `bool`.
    Bool,
    /// `u8`.
    U8,
    /// `u16`.
    U16,
    /// `u32`.
    U32,
    /// `u64`.
    U64,
    /// `s32`.
    S32,
    /// `s64`.
    S64,
    /// `string`.
    Str,
    /// `list<u8>`.
    Bytes,
    /// A host handle.
    Handle,
    /// `f32`, only in a host contract.
    F32,
    /// `f64`, only in a host contract.
    F64,
    /// A record, tuple, option or list, only in a host contract: how it reads in the
    /// reference.
    Host(&'static str),
}

impl Ty {
    /// The Rust type in the trait.
    pub fn rust(self) -> &'static str {
        match self {
            Self::Unit => "()",
            Self::Bool => "bool",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::S32 => "i32",
            Self::S64 => "i64",
            Self::Str => "String",
            Self::Bytes => "Vec<u8>",
            Self::Handle => "Handle",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::Host(shown) => shown,
        }
    }
}

/// A plugin contract carries the types that a dynamic call holds. A host contract is linked
/// function by function, so it may also carry floats, and records, tuples, options and
/// lists of them.
pub(super) fn ty_of(resolve: &Resolve, t: Type, host: bool) -> Result<Ty> {
    let of_host = |shown: String| Ty::Host(shown.leak());
    Ok(match t {
        Type::Bool => Ty::Bool,
        Type::U8 => Ty::U8,
        Type::U16 => Ty::U16,
        Type::U32 => Ty::U32,
        Type::U64 => Ty::U64,
        Type::S32 => Ty::S32,
        Type::S64 => Ty::S64,
        Type::F32 if host => Ty::F32,
        Type::F64 if host => Ty::F64,
        Type::String => Ty::Str,
        Type::Id(id) => {
            let def = &resolve.types[id];
            match &def.kind {
                TypeDefKind::Type(inner) => ty_of(resolve, *inner, host)?,
                TypeDefKind::List(Type::U8) => Ty::Bytes,
                TypeDefKind::Record(_) if is_handle(resolve, def) => Ty::Handle,
                TypeDefKind::Record(_) if host => of_host(def.name.clone().unwrap_or_default()),
                TypeDefKind::Tuple(tuple) if host => {
                    let fields = tuple.types.iter();
                    let fields = fields
                        .map(|t| Ok(ty_of(resolve, *t, host)?.rust()))
                        .collect::<Result<Vec<_>>>()?;
                    of_host(format!("({})", fields.join(", ")))
                }
                TypeDefKind::List(inner) if host => {
                    of_host(format!("Vec<{}>", ty_of(resolve, *inner, host)?.rust()))
                }
                TypeDefKind::Option(inner) if host => {
                    of_host(format!("Option<{}>", ty_of(resolve, *inner, host)?.rust()))
                }
                _ => bail!(
                    "type {:?} is not supported in 0.0.2 contracts (bool, u8..u64, s32, s64, string, list<u8>, handles)",
                    def.name
                ),
            }
        }
        other => bail!("type {other:?} is not supported in 0.0.2 contracts"),
    })
}

/// A host handle is a record named `*-handle` in `host:types`. Any other
/// record, and any raw ID type, is refused: arguments use host handles,
/// never raw IDs.
fn is_handle(resolve: &Resolve, def: &wit_parser::TypeDef) -> bool {
    let TypeOwner::Interface(owner) = def.owner else {
        return false;
    };
    let pkg = resolve.interfaces[owner]
        .package
        .map(|p| &resolve.packages[p].name);
    def.name.as_deref().is_some_and(|n| n.ends_with("-handle"))
        && pkg.is_some_and(|p| p.namespace == "host" && p.name == "types")
}
