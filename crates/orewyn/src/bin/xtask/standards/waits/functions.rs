//! The functions of a file: a function that ends in a fixed wait is one itself, for the rest
//! of its file.

use std::collections::BTreeSet;

use syn::visit::{self, Visit};
use syn::{Block, File, ImplItemFn, ItemFn};

use super::flow;
use super::names::Names;

/// The lines of the fixed waits in `text` that an assertion relies on.
pub(super) fn fixed_waits(text: &str) -> syn::Result<Vec<usize>> {
    let file = syn::parse_file(text)?;
    let mut names = Names::of(&file);
    loop {
        let found = read(&file, &names);
        if !names.learn(found.functions, found.methods) {
            return Ok(found.lines.into_iter().collect());
        }
    }
}

fn read(file: &File, names: &Names) -> Found {
    let mut functions = Functions {
        names,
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
    found: Found,
}

impl Functions<'_> {
    /// Reads one function and says whether it ends in a fixed wait.
    fn read(&mut self, block: &Block) -> bool {
        let (mut refused, ends) = flow::read(self.names, block);
        self.found.lines.append(&mut refused);
        ends
    }
}

impl<'ast> Visit<'ast> for Functions<'_> {
    fn visit_item_fn(&mut self, f: &'ast ItemFn) {
        visit::visit_item_fn(self, f);
        if self.read(&f.block) {
            self.found.functions.insert(f.sig.ident.to_string());
        }
    }

    fn visit_impl_item_fn(&mut self, f: &'ast ImplItemFn) {
        visit::visit_impl_item_fn(self, f);
        if self.read(&f.block) {
            self.found.methods.insert(f.sig.ident.to_string());
        }
    }
}
