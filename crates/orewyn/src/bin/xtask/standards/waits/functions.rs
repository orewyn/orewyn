//! The functions of a file: a function that ends in a fixed wait is one itself, for the rest
//! of its file.

use std::collections::BTreeSet;

use syn::visit::{self, Visit};
use syn::{Block, File, ImplItemFn, ItemFn};

use super::flow;
use super::names::Names;

/// The lines of the fixed waits in `text` that an assertion relies on.
pub(super) fn fixed_waits(path: &str, text: &str) -> syn::Result<Vec<usize>> {
    let windows: &[&str] = if path.starts_with(SHARED) {
        &WINDOWS
    } else {
        &[]
    };
    let file = syn::parse_file(text)?;
    let mut names = Names::of(&file);
    loop {
        let found = read(&file, &names, windows);
        if !names.learn(found.functions, found.methods) {
            return Ok(found.lines.into_iter().collect());
        }
    }
}

/// The folder of the helpers that the tests of the instance share.
const SHARED: &str = "crates/orewyn/tests/it/common/";

/// The shared helpers whose fixed wait is what they are for: they assert in a window that
/// nothing comes or changes.
const WINDOWS: [&str; 2] = ["nothing_for", "stays"];

fn read(file: &File, names: &Names, windows: &[&str]) -> Found {
    let mut functions = Functions {
        names,
        windows,
        found: Found::default(),
    };
    functions.visit_file(file);
    functions.found
}

/// The lines of the refused waits, and the functions and methods that end in a fixed wait.
#[derive(Default)]
struct Found {
    lines: BTreeSet<usize>,
    functions: BTreeSet<String>,
    methods: BTreeSet<String>,
}

/// Reads each function of a file.
struct Functions<'a> {
    names: &'a Names,
    windows: &'a [&'a str],
    found: Found,
}

impl Functions<'_> {
    /// Reads one function and says whether it ends in a fixed wait.
    fn read(&mut self, name: &str, block: &Block) -> bool {
        let (mut refused, ends) = flow::read(self.names, block);
        if !self.windows.contains(&name) {
            self.found.lines.append(&mut refused);
        }
        ends
    }
}

impl<'ast> Visit<'ast> for Functions<'_> {
    fn visit_item_fn(&mut self, f: &'ast ItemFn) {
        visit::visit_item_fn(self, f);
        let name = f.sig.ident.to_string();
        if self.read(&name, &f.block) {
            self.found.functions.insert(name);
        }
    }

    fn visit_impl_item_fn(&mut self, f: &'ast ImplItemFn) {
        visit::visit_impl_item_fn(self, f);
        let name = f.sig.ident.to_string();
        if self.read(&name, &f.block) {
            self.found.methods.insert(name);
        }
    }
}
