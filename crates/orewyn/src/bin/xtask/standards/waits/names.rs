//! Which calls of a file are fixed waits.

use std::collections::BTreeSet;

use syn::visit::Visit;
use syn::{Expr, File};

/// The functions that read for a time, and the methods that do, each with how many arguments
/// it has. A file that defines one of these names means its own.
const FUNCTIONS: [(&str, usize); 6] = [
    ("seen", 2),
    ("others", 2),
    ("acked", 2),
    ("walk", 2),
    ("during", 3),
    ("sleep", 1),
];
const METHODS: [(&str, usize); 9] = [
    ("wait", 1),
    ("seen_in", 1),
    ("seen_for", 1),
    ("others_in", 1),
    ("others_for", 1),
    ("effected_in", 1),
    ("effected_for", 1),
    ("fought_in", 1),
    ("fought_for", 1),
];

/// What the file calls a fixed wait besides [`FUNCTIONS`] and [`METHODS`].
#[derive(Default)]
pub(super) struct Names {
    defined: Defined,
    functions: BTreeSet<String>,
    methods: BTreeSet<String>,
}

/// The names of the functions and methods that the file defines.
#[derive(Default)]
struct Defined(BTreeSet<String>);

impl<'ast> Visit<'ast> for Defined {
    fn visit_signature(&mut self, s: &'ast syn::Signature) {
        self.0.insert(s.ident.to_string());
    }
}

impl Names {
    /// The names that `file` defines, none of them known to wait yet.
    pub(super) fn of(file: &File) -> Self {
        let mut names = Self::default();
        names.defined.visit_file(file);
        names
    }

    /// Adds functions and methods that end in a fixed wait, and says whether one is new.
    pub(super) fn learn(&mut self, functions: BTreeSet<String>, methods: BTreeSet<String>) -> bool {
        let known = self.functions.len() + self.methods.len();
        self.functions.extend(functions);
        self.methods.extend(methods);
        self.functions.len() + self.methods.len() > known
    }

    /// Whether `call` is a fixed wait.
    pub(super) fn waits(&self, call: &Expr) -> bool {
        let standard = |all: &[(&str, usize)], name: &str, count| {
            all.contains(&(name, count)) && !self.defined.0.contains(name)
        };
        match call {
            Expr::Call(call) => {
                let Expr::Path(path) = &*call.func else {
                    return false;
                };
                let Some(last) = path.path.segments.last() else {
                    return false;
                };
                let name = last.ident.to_string();
                let own = path.path.segments.len() == 1 && self.functions.contains(&name);
                own || standard(&FUNCTIONS, &name, call.args.len())
            }
            Expr::MethodCall(call) => {
                let name = call.method.to_string();
                self.methods.contains(&name) || standard(&METHODS, &name, call.args.len())
            }
            _ => false,
        }
    }
}
