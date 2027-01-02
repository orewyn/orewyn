//! Which imports a component has, and whether a manifest may use them.

use wasmtime::Engine;
use wasmtime::component::Component;
use wasmtime::component::Type;
use wasmtime::component::types::{ComponentFunc, ComponentItem};

use super::functions;
use crate::plugin::Manifest;
use crate::plugin::host::allow::allow;
use crate::plugin::host::send;

/// An import that asks the manifest for something.
pub(super) struct Import {
    name: String,
    functions: Vec<String>,
}

impl Import {
    /// The contract that the import is of, without its version.
    pub(super) fn contract(&self) -> &str {
        self.name.split_once('@').map_or(&self.name, |(c, _)| c)
    }
}

/// The imports of `component` that a manifest has to allow.
///
/// # Errors
///
/// A reason that names an import that no plugin could use.
pub(super) fn imports(engine: &Engine, component: &Component) -> Result<Vec<Import>, String> {
    let mut imports = Vec::new();
    for (name, item) in component.component_type().imports(engine) {
        let ComponentItem::ComponentInstance(inst) = item.ty else {
            return Err(format!("it imports `{name}`, which is not an interface"));
        };
        let mut names = Vec::new();
        for (f, ty) in functions(engine, &inst) {
            returns_result(&ty).map_err(|why| format!("it imports `{f}` of `{name}` {why}"))?;
            names.push(f.to_owned());
        }
        let import = Import {
            name: name.to_owned(),
            functions: names,
        };
        if !send::needs_no_permission(import.contract(), import.functions.is_empty()) {
            imports.push(import);
        }
    }
    Ok(imports)
}

/// Refuses the imports that the plugin may not use.
///
/// # Errors
///
/// A reason that names the import that the plugin may not use.
pub(super) fn allowed(imports: &[Import], manifest: &Manifest) -> Result<(), String> {
    for import in imports {
        let version = import.name.split_once('@').map_or("", |(_, v)| v);
        let functions: Vec<&str> = import.functions.iter().map(String::as_str).collect();
        allow(
            manifest,
            import.contract(),
            version,
            &import.name,
            &functions,
        )?;
    }
    Ok(())
}

/// Refuses an import that does not answer with the one `result` of every contract
/// function (CWE-248): the host function would have nowhere to put its answer.
fn returns_result(ty: &ComponentFunc) -> Result<(), &'static str> {
    let mut results = ty.results();
    match (results.next(), results.next()) {
        (Some(Type::Result(_)), None) => Ok(()),
        _ => Err("with a signature that is not the contract's: it must return one `result`"),
    }
}
