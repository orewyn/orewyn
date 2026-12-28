//! The Rust text of one contract.

use std::fmt::Write as _;

use crate::model::{Contract, Func, Kind, Ty};

fn params_sig(f: &Func) -> String {
    f.params
        .iter()
        .map(|(n, t)| format!("{n}: {}", t.rust()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The signature of a method, without what follows it.
fn signature(f: &Func) -> String {
    format!(
        "fn {}(&self, {}) -> Result<{}, ContractError>",
        f.rust_name,
        params_sig(f),
        f.ok.rust()
    )
}

fn names(f: &Func) -> String {
    f.params
        .iter()
        .map(|(n, _)| n.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

fn accessor(t: Ty) -> &'static str {
    match t {
        Ty::Unit => "unit",
        Ty::Bool => "boolean",
        Ty::U8 => "u8",
        Ty::U16 => "u16",
        Ty::U32 => "u32",
        Ty::U64 => "u64",
        Ty::S32 => "s32",
        Ty::S64 => "s64",
        Ty::Str => "string",
        Ty::Handle => "handle",
        // Not reached: a contract with these has no adapter.
        Ty::Bytes | Ty::F32 | Ty::F64 | Ty::Host(_) => "bytes",
    }
}

/// The Rust module of one contract.
fn contract(c: &Contract) -> String {
    let mut o = String::new();
    let t = &c.trait_name;
    let exclusive = c.kind != Kind::Shared;
    let engine = c.engine;
    let functions: String = c
        .funcs
        .iter()
        .map(|f| format!("\"{}\"", f.wit_name))
        .collect::<Vec<_>>()
        .join(", ");
    if !c.is_dynamic() {
        super::typed::info(&mut o, c, exclusive, &functions);
        return o;
    }
    // Clippy counts `self`, and takes 7.
    let allow = if c.funcs.iter().any(|f| f.params.len() >= 7) {
        "#[allow(clippy::too_many_arguments, reason = \"the parameters of the WIT function\")]\n"
    } else {
        ""
    };
    let _ = write!(
        o,
        "//! The contract `{id}` version {version}.\n\n\
         #![allow(unused_imports, unused_mut, dead_code, clippy::pedantic, reason = \"generated code\")]\n\n\
         use std::sync::Arc;\n\n\
         use crate::plugin::contracts::args::{{Args, from_value}};\n\
         use crate::plugin::contracts::{{ContractError, ContractInfo, DynContract, Handle, HandleCheck, Registry, RegistryError, Value}};\n\n\
         /// What the registry knows about this contract.\n\
         pub const INFO: ContractInfo = ContractInfo {{ id: \"{id}\", version: \"{version}\", exclusive: {exclusive}, engine: {engine}, functions: &[{functions}] }};\n\n\
         /// The contract `{id}`.\n\
         {allow}pub trait {t}: Send + Sync {{\n",
        id = c.id,
        version = c.version,
    );
    for f in &c.funcs {
        let _ = writeln!(
            o,
            "    /// `{}`.\n    ///\n    /// # Errors\n    ///\n    /// The provider's error, or why the call failed.\n    {};",
            f.wit_name,
            signature(f)
        );
    }
    o.push_str("}\n\n");
    guard(&mut o, c);
    adapter(&mut o, c);
    proxy(&mut o, c);
    register(&mut o, c);
    o
}

fn guard(o: &mut String, c: &Contract) {
    let t = &c.trait_name;
    let _ = write!(
        o,
        "/// Checks every handle argument, then calls the provider.\n\
         struct Guard {{\n    inner: Arc<dyn {t}>,\n    handles: Arc<dyn HandleCheck>,\n}}\n\n\
         impl {t} for Guard {{\n"
    );
    for f in &c.funcs {
        let _ = writeln!(o, "    {} {{", signature(f));
        for (n, ty) in &f.params {
            if *ty == Ty::Handle {
                let _ = writeln!(
                    o,
                    "        if !self.handles.is_valid({n}) {{\n            return Err(ContractError::InvalidHandle({n}));\n        }}"
                );
            }
        }
        let _ = writeln!(
            o,
            "        self.inner.{}({})\n    }}",
            f.rust_name,
            names(f)
        );
    }
    o.push_str("}\n\n");
}

fn adapter(o: &mut String, c: &Contract) {
    let t = &c.trait_name;
    let _ = write!(
        o,
        "/// Lets a caller that uses dynamic values call a typed provider.\n\
         pub struct Adapter(pub Arc<dyn {t}>);\n\n\
         impl DynContract for Adapter {{\n\
         \x20   fn call(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {{\n\
         \x20       match function {{\n"
    );
    for f in &c.funcs {
        let _ = writeln!(
            o,
            "            \"{}\" => {{\n                let mut a = Args::new(\"{}\", args);",
            f.wit_name, f.wit_name
        );
        for (n, ty) in &f.params {
            let _ = writeln!(o, "                let {n} = a.{}()?;", accessor(*ty));
        }
        let call = format!("self.0.{}({})", f.rust_name, names(f));
        let _ = writeln!(
            o,
            "                a.done()?;\n                {call}.map(Value::from)\n            }}"
        );
    }
    o.push_str(
        "            other => Err(ContractError::BadCall(format!(\"no function `{other}`\"))),\n        }\n    }\n}\n\n",
    );
}

fn proxy(o: &mut String, c: &Contract) {
    let t = &c.trait_name;
    let _ = write!(
        o,
        "/// Lets typed callers use a provider that answers dynamic values, such as a WebAssembly plugin.\n\
         pub struct Proxy(pub Arc<dyn DynContract>);\n\n\
         impl {t} for Proxy {{\n"
    );
    for f in &c.funcs {
        let args: Vec<String> = f
            .params
            .iter()
            .map(|(n, _)| format!("Value::from({n})"))
            .collect();
        let _ = writeln!(
            o,
            "    {} {{\n        from_value(self.0.call(\"{}\", vec![{}])?)\n    }}",
            signature(f),
            f.wit_name,
            args.join(", ")
        );
    }
    o.push_str("}\n\n");
}

fn register(o: &mut String, c: &Contract) {
    let t = &c.trait_name;
    let _ = write!(
        o,
        "/// Registers a provider. A native crate passes its own implementation.\n\
         ///\n/// # Errors\n///\n/// Fails when an exclusive contract has a provider already.\n\
         pub fn provide(reg: &Registry, plugin: &str, provider: Arc<dyn {t}>) -> Result<(), RegistryError> {{\n\
         \x20   let guarded: Arc<dyn {t}> = Arc::new(Guard {{ inner: provider, handles: reg.handles() }});\n\
         \x20   reg.insert(&INFO, plugin, Arc::new(Arc::clone(&guarded)), Arc::new(Adapter(guarded)))\n}}\n\n\
         /// Registers a provider that answers dynamic values, such as a WebAssembly plugin.\n\
         ///\n/// # Errors\n///\n/// Fails when an exclusive contract has a provider already.\n\
         pub fn provide_dynamic(reg: &Registry, plugin: &str, provider: Arc<dyn DynContract>) -> Result<(), RegistryError> {{\n\
         \x20   provide(reg, plugin, Arc::new(Proxy(provider)))\n}}\n\n\
         /// The provider, native or WebAssembly. The caller cannot tell which.\n\
         #[must_use]\n\
         pub fn get(reg: &Registry) -> Option<Arc<dyn {t}>> {{\n\
         \x20   get_all(reg).into_iter().next()\n}}\n\n\
         /// Every provider, in plugin-ID order.\n\
         #[must_use]\n\
         pub fn get_all(reg: &Registry) -> Vec<Arc<dyn {t}>> {{\n\
         \x20   reg.typed(INFO.id)\n\
         \x20       .iter()\n\
         \x20       .filter_map(|p| p.downcast_ref::<Arc<dyn {t}>>().cloned())\n\
         \x20       .collect()\n}}\n"
    );
}

/// One file that holds a module for each contract and the list of them, for `include!`.
pub fn module(contracts: &[Contract]) -> String {
    let mut o = String::from(
        "use std::sync::Arc;\n\nuse crate::plugin::contracts::{ContractInfo, DynContract, Registry, RegistryError};\n\n",
    );
    for c in contracts {
        let _ = writeln!(o, "pub mod {} {{\n{}}}", c.module, contract(c));
    }
    o.push_str(
        "\n/// Every contract that `wit/` defines.\npub const CONTRACTS: &[ContractInfo] = &[\n",
    );
    for c in contracts {
        let _ = writeln!(o, "    {}::INFO,", c.module);
    }
    o.push_str(
        "];\n\n/// Registers a dynamic provider of the contract with this ID.\n///\n/// # Errors\n///\n/// Fails if the contract is unknown or exclusive and provided already.\n\
         #[allow(clippy::too_many_lines, reason = \"one arm for each contract\")]\n\
         pub fn provide_dynamic(\n    reg: &Registry,\n    contract: &str,\n    plugin: &str,\n    provider: Arc<dyn DynContract>,\n) -> Result<(), RegistryError> {\n    match contract {\n",
    );
    for c in contracts.iter().filter(|c| c.is_dynamic()) {
        let _ = writeln!(
            o,
            "        \"{}\" => {}::provide_dynamic(reg, plugin, provider),",
            c.id, c.module
        );
    }
    o.push_str("        other => Err(RegistryError::Unknown(other.to_owned())),\n    }\n}\n");
    o
}
