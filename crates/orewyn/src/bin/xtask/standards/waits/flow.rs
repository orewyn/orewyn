//! The fixed waits of a function that an assertion relies on.
//!
//! The statements are read in their order. A fixed wait is refused when
//! - the next thing after it, before anything else is waited for, is an assertion, or
//! - an assertion or an `unwrap` reads what the wait gave, however much later.
//!
//! A wait inside a loop that ends early is a poll and passes. What a function of another file
//! waits for is not known here.

use std::collections::BTreeSet;

use proc_macro2::{Ident, TokenStream, TokenTree};
use quote::ToTokens;
use syn::parse::Parser as _;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned as _;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Token};

use super::names::Names;

/// The lines of the refused waits of a function, and whether it ends in a fixed wait.
pub(super) fn read(names: &Names, function: &Block) -> (BTreeSet<usize>, bool) {
    let mut flow = Flow::new(names);
    flow.visit_block(function);
    (flow.refused, flow.last.is_some())
}

/// The names that hold what the wait of a line gave.
struct Given {
    line: usize,
    names: BTreeSet<String>,
}

/// One function, read from top to bottom.
struct Flow<'a> {
    names: &'a Names,
    /// The line of the fixed wait that nothing came after yet.
    last: Option<usize>,
    given: Vec<Given>,
    /// The line of each fixed wait so far.
    waits: Vec<usize>,
    refused: BTreeSet<usize>,
    /// How many loops that end early the current code is inside of.
    polls: usize,
}

impl<'a> Flow<'a> {
    fn new(names: &'a Names) -> Self {
        Self {
            names,
            last: None,
            given: Vec::new(),
            waits: Vec::new(),
            refused: BTreeSet::new(),
            polls: 0,
        }
    }

    /// An assertion that reads `words`.
    fn assertion(&mut self, words: &BTreeSet<String>) {
        self.refused.extend(self.last.take());
        self.uses(words);
    }

    /// Refuses the waits that gave one of `words`.
    fn uses(&mut self, words: &BTreeSet<String>) {
        let read = self.given.iter().filter(|g| !g.names.is_disjoint(words));
        self.refused.extend(read.map(|g| g.line));
    }

    /// `names` now hold what `words` held, and what the waits since `before` gave.
    fn bind(&mut self, names: &BTreeSet<String>, words: &BTreeSet<String>, before: usize) {
        let given: Vec<Given> = self
            .given
            .iter()
            .filter(|g| !g.names.is_disjoint(words))
            .map(|g| g.line)
            .chain(self.waits.iter().skip(before).copied())
            .map(|line| Given {
                line,
                names: names.clone(),
            })
            .collect();
        for old in &mut self.given {
            old.names.retain(|name| !names.contains(name));
        }
        self.given.extend(given);
    }

    /// A closure or a block that runs at a time of its own.
    fn apart(&mut self, visit: impl FnOnce(&mut Self)) {
        let mut inner = Flow::new(self.names);
        visit(&mut inner);
        self.refused.append(&mut inner.refused);
    }

    fn poll(&mut self, visit: impl FnOnce(&mut Self)) {
        self.polls += 1;
        visit(self);
        self.polls -= 1;
    }
}

impl<'ast> Visit<'ast> for Flow<'_> {
    /// A function inside a function is read by itself.
    fn visit_item(&mut self, _: &'ast syn::Item) {}

    fn visit_local(&mut self, local: &'ast syn::Local) {
        let Some(init) = &local.init else { return };
        let before = self.waits.len();
        self.visit_expr(&init.expr);
        let names = words(&local.pat);
        self.bind(&names, &words(&init.expr), before);
        if let Some((_, other)) = &init.diverge {
            // What the pattern does not match is what the other branch fails for.
            if words(other).contains("panic") {
                self.assertion(&names);
            }
        }
    }

    fn visit_expr(&mut self, e: &'ast Expr) {
        visit::visit_expr(self, e);
        if !self.names.waits(e) {
            return;
        }
        if self.polls > 0 {
            self.last = None;
        } else {
            let line = e.span().start().line;
            self.waits.push(line);
            self.last = Some(line);
        }
    }

    fn visit_expr_await(&mut self, e: &'ast syn::ExprAwait) {
        self.visit_expr(&e.base);
        if !self.names.waits(&e.base) {
            self.last = None;
        }
    }

    /// `unwrap` and `expect` assert that something is there, unless they only take the wait
    /// itself out of its result.
    fn visit_expr_method_call(&mut self, e: &'ast syn::ExprMethodCall) {
        let before = self.waits.len();
        visit::visit_expr_method_call(self, e);
        let unwraps = e.method == "unwrap" || e.method == "expect";
        if unwraps && !matches!(&*e.receiver, Expr::Await(_)) {
            self.uses(&words(&e.receiver));
            self.refused.extend(self.waits.iter().skip(before));
        }
    }

    fn visit_expr_call(&mut self, e: &'ast syn::ExprCall) {
        visit::visit_expr_call(self, e);
        let name = words(&e.func);
        if name.iter().any(|name| name.starts_with("assert_")) {
            self.assertion(&words(&e.args));
        }
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        let arguments = Punctuated::<Expr, Token![,]>::parse_terminated;
        let name = m.path.segments.last().map(|s| s.ident.to_string());
        let before = self.waits.len();
        if let Ok(arguments) = arguments.parse2(m.tokens.clone()) {
            // Only the bare wait of an argument is known by its place in the macro.
            arguments.iter().for_each(|e| self.visit_expr(e));
        }
        if name.is_some_and(|n| n.starts_with("assert")) {
            self.refused.extend(self.waits.iter().skip(before));
            self.assertion(&words(&m.tokens));
        }
    }

    /// A `match` with an arm that panics asserts that another arm matches. A `panic!` anywhere
    /// else only reports, also after a last look at what is there.
    fn visit_expr_match(&mut self, e: &'ast syn::ExprMatch) {
        self.visit_expr(&e.expr);
        if e.arms.iter().any(|arm| words(&arm.body).contains("panic")) {
            self.assertion(&words(&e.expr));
        }
        e.arms.iter().for_each(|arm| self.visit_arm(arm));
    }

    fn visit_expr_while(&mut self, e: &'ast syn::ExprWhile) {
        self.poll(|flow| visit::visit_expr_while(flow, e));
    }

    fn visit_expr_loop(&mut self, e: &'ast syn::ExprLoop) {
        self.poll(|flow| visit::visit_expr_loop(flow, e));
    }

    fn visit_expr_for_loop(&mut self, e: &'ast syn::ExprForLoop) {
        let ends_early = words(&e.body);
        if ends_early.contains("break") || ends_early.contains("return") {
            self.poll(|flow| visit::visit_expr_for_loop(flow, e));
        } else {
            visit::visit_expr_for_loop(self, e);
        }
    }

    fn visit_expr_closure(&mut self, e: &'ast syn::ExprClosure) {
        self.apart(|flow| flow.visit_expr(&e.body));
    }

    fn visit_expr_async(&mut self, e: &'ast syn::ExprAsync) {
        self.apart(|flow| flow.visit_block(&e.block));
    }
}

/// Every word of some code, apart from those in its strings.
fn words(code: &impl ToTokens) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    collect(code.to_token_stream(), &mut all);
    all
}

fn collect(tokens: TokenStream, all: &mut BTreeSet<String>) {
    for token in tokens {
        match token {
            TokenTree::Group(group) => collect(group.stream(), all),
            TokenTree::Ident(word) => {
                all.insert(Ident::to_string(&word));
            }
            TokenTree::Punct(_) | TokenTree::Literal(_) => {}
        }
    }
}
