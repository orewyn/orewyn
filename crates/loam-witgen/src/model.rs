//! Contracts read from `wit/`: the interfaces that plugins call each other through.

use std::path::Path;

pub use crate::ty::Ty;
use anyhow::{Context, Result, bail};
use wit_parser::{
    Function, InterfaceId, PackageId, Resolve, Type, TypeDefKind, TypeOwner, WorldId,
};

/// One function of a contract.
pub struct Func {
    /// The name in WIT.
    pub wit_name: String,
    /// The name in Rust.
    pub rust_name: String,
    /// Parameter names and types.
    pub params: Vec<(String, Ty)>,
    /// The ok type of the result.
    pub ok: Ty,
}

/// How many providers a contract has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One provider.
    Exclusive,
    /// Many providers.
    Shared,
    /// Implemented by the host itself.
    Host,
}

/// A contract: one WIT interface with functions and a `loam:contract` marker.
pub struct Contract {
    /// `namespace:package/interface`.
    pub id: String,
    /// The package version.
    pub version: String,
    /// The kind of the `loam:contract` marker.
    pub kind: Kind,
    /// The Rust module name.
    pub module: String,
    /// The Rust trait name.
    pub trait_name: String,
    /// The functions.
    pub funcs: Vec<Func>,
}

/// Everything the generator reads.
pub struct Wit {
    /// The parsed WIT.
    pub resolve: Resolve,
    /// The contracts of the packages that were read.
    pub contracts: Vec<Contract>,
    /// The worlds of the root package.
    pub worlds: Vec<(String, WorldId)>,
}

fn pascal(s: &str) -> String {
    s.split(['-', '_'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn snake(s: &str) -> String {
    s.replace(['-', '/', ':'], "_")
}

/// Reads `wit/` and checks the rules that the platform sets for contracts.
/// Reads `dir` (the root package and its `deps`).
pub fn load(dir: &Path) -> Result<Wit> {
    let mut resolve = Resolve::default();
    let (root, _) = resolve
        .push_path(dir)
        .with_context(|| format!("reading {}", dir.display()))?;
    let mut contracts = Vec::new();
    let mut problems = Vec::new();
    let ids: Vec<InterfaceId> = resolve.interfaces.iter().map(|(id, _)| id).collect();
    for id in ids {
        match contract_of(&resolve, id, root) {
            Ok(Some(c)) => contracts.push(c),
            Ok(None) => {}
            Err(e) => problems.push(format!("{e:#}")),
        }
    }
    if !problems.is_empty() {
        bail!(
            "wit/ breaks the contract rules:\n  {}",
            problems.join("\n  ")
        );
    }
    contracts.sort_by(|a, b| a.id.cmp(&b.id));
    let worlds = resolve.packages[root]
        .worlds
        .iter()
        .map(|(n, w)| (n.clone(), *w))
        .collect();
    Ok(Wit {
        resolve,
        contracts,
        worlds,
    })
}

pub(crate) fn contract_of(
    resolve: &Resolve,
    id: InterfaceId,
    root: PackageId,
) -> Result<Option<Contract>> {
    let iface = &resolve.interfaces[id];
    let (Some(name), Some(pkg)) = (&iface.name, iface.package) else {
        return Ok(None);
    };
    let pkg_name = &resolve.packages[pkg].name;
    let full = format!("{}:{}/{name}", pkg_name.namespace, pkg_name.name);
    // The rule that holds for every function of every interface.
    for f in iface.functions.values() {
        result_parts(resolve, f).with_context(|| format!("{full}.{}", f.name))?;
    }
    if iface.functions.is_empty() {
        return Ok(None);
    }
    let docs = iface.docs.contents.as_deref().unwrap_or_default();
    let kind = match docs
        .lines()
        .find_map(|l| l.trim().strip_prefix("loam:contract "))
    {
        Some("exclusive") => Kind::Exclusive,
        Some("shared") => Kind::Shared,
        Some("host") => Kind::Host,
        // An interface that only the host calls, with its own typed calls:
        // no contract trait is generated, the worlds still bind it for plugins.
        Some("hook") => return Ok(None),
        Some(other) => bail!("{full}: unknown loam:contract kind {other:?}"),
        None if pkg == root => return Ok(None),
        None => bail!("{full}: add `loam:contract exclusive|shared|host` to its doc comment"),
    };
    let mut funcs = Vec::new();
    for f in iface.functions.values() {
        funcs.push(func_of(resolve, f).with_context(|| format!("{full}.{}", f.name))?);
    }
    let version = pkg_name
        .version
        .as_ref()
        .map(ToString::to_string)
        .with_context(|| format!("{full}: the package needs a version"))?;
    let trait_name = if pkg_name.name == *name {
        pascal(name)
    } else {
        format!("{}{}", pascal(&pkg_name.name), pascal(name))
    };
    Ok(Some(Contract {
        module: snake(&full),
        id: full,
        version,
        kind,
        trait_name,
        funcs,
    }))
}

/// The ok type of a function that returns `result<T, string>`; fails
/// for any other return.
fn result_parts(resolve: &Resolve, f: &Function) -> Result<Option<Type>> {
    let Some(Type::Id(rid)) = f.result else {
        bail!("returns no result; every contract function returns result<_, string>");
    };
    let TypeDefKind::Result(r) = &resolve.types[rid].kind else {
        bail!("does not return a result; every contract function returns result<_, string>");
    };
    if r.err != Some(Type::String) {
        bail!("the error type must be string");
    }
    Ok(r.ok)
}

fn result_ok(resolve: &Resolve, f: &Function) -> Result<Ty> {
    match result_parts(resolve, f)? {
        None => Ok(Ty::Unit),
        Some(t) => ty_of(resolve, t),
    }
}

fn func_of(resolve: &Resolve, f: &Function) -> Result<Func> {
    let mut params = Vec::new();
    for p in &f.params {
        let ty = ty_of(resolve, p.ty)?;
        let raw_id = p.name == "id" || p.name == "entity" || p.name.ends_with("-id");
        if raw_id && ty != Ty::Handle {
            bail!(
                "parameter `{}` looks like a raw ID; arguments use host handles, never raw IDs",
                p.name
            );
        }
        params.push((snake(&p.name), ty));
    }
    Ok(Func {
        wit_name: f.name.clone(),
        rust_name: snake(&f.name),
        params,
        ok: result_ok(resolve, f)?,
    })
}

fn ty_of(resolve: &Resolve, t: Type) -> Result<Ty> {
    Ok(match t {
        Type::Bool => Ty::Bool,
        Type::U8 => Ty::U8,
        Type::U16 => Ty::U16,
        Type::U32 => Ty::U32,
        Type::U64 => Ty::U64,
        Type::S32 => Ty::S32,
        Type::S64 => Ty::S64,
        Type::String => Ty::Str,
        Type::Id(id) => {
            let def = &resolve.types[id];
            match &def.kind {
                TypeDefKind::Type(inner) => ty_of(resolve, *inner)?,
                TypeDefKind::List(Type::U8) => Ty::Bytes,
                TypeDefKind::Record(_) if is_handle(resolve, def) => Ty::Handle,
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
