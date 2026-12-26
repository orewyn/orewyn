//! Contracts read from `wit/`: the interfaces that plugins call each other through.

use std::path::Path;

pub use crate::tools::witgen::ty::Ty;
use crate::tools::witgen::ty::ty_of;
use anyhow::{Context, Result, bail};
use wit_parser::{
    Function, InterfaceId, PackageId, Resolve, Type, TypeDefKind, WorldId,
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

/// A contract: one WIT interface with functions and an `orewyn:contract` marker.
pub struct Contract {
    /// `namespace:package/interface`.
    pub id: String,
    /// The package version.
    pub version: String,
    /// The kind of the `orewyn:contract` marker.
    pub kind: Kind,
    /// Marked `orewyn:contract engine ...`: the core defines it and a foundation implements it.
    pub engine: bool,
    /// The Rust module name.
    pub module: String,
    /// The Rust trait name.
    pub trait_name: String,
    /// The functions.
    pub funcs: Vec<Func>,
}

impl Contract {
    /// Whether every type is one that a dynamic call carries, so that the contract has a
    /// trait that a provider implements.
    pub fn is_dynamic(&self) -> bool {
        let dynamic = |t: &Ty| !matches!(t, Ty::F32 | Ty::F64 | Ty::Host(_));
        self.funcs
            .iter()
            .all(|f| dynamic(&f.ok) && f.params.iter().all(|(_, t)| dynamic(t)))
    }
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
        match contract_of(&resolve, id, root, true) {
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
    allow_engine: bool,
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
    let Some((engine, kind)) =
        crate::tools::witgen::mark::read(docs, &full, pkg == root, allow_engine)?
    else {
        return Ok(None);
    };
    let mut funcs = Vec::new();
    let host = kind == Kind::Host;
    for f in iface.functions.values() {
        funcs.push(func_of(resolve, f, host).with_context(|| format!("{full}.{}", f.name))?);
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
        engine,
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

fn result_ok(resolve: &Resolve, f: &Function, host: bool) -> Result<Ty> {
    match result_parts(resolve, f)? {
        None => Ok(Ty::Unit),
        Some(t) => ty_of(resolve, t, host),
    }
}

fn func_of(resolve: &Resolve, f: &Function, host: bool) -> Result<Func> {
    let mut params = Vec::new();
    for p in &f.params {
        let ty = ty_of(resolve, p.ty, host)?;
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
        ok: result_ok(resolve, f, host)?,
    })
}
