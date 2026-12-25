//! The score of a function: its cognitive complexity.

use syn::visit::{self, Visit};
use syn::{BinOp, Block, Expr, ImplItemFn, ItemFn, Signature, TraitItemFn};

/// One function and its score.
pub(super) struct Scored {
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) score: usize,
}

/// The score of every function in `text`, in the order they end.
pub(super) fn scores(text: &str) -> syn::Result<Vec<Scored>> {
    let mut functions = Functions(Vec::new());
    functions.visit_file(&syn::parse_file(text)?);
    Ok(functions.0)
}

/// Finds the functions of a file, also those inside others.
struct Functions(Vec<Scored>);

impl Functions {
    fn add(&mut self, signature: &Signature, block: &Block) {
        let mut score = Score::default();
        score.visit_block(block);
        self.0.push(Scored {
            name: signature.ident.to_string(),
            line: signature.ident.span().start().line,
            score: score.total,
        });
    }
}

impl<'ast> Visit<'ast> for Functions {
    fn visit_item_fn(&mut self, f: &'ast ItemFn) {
        visit::visit_item_fn(self, f);
        self.add(&f.sig, &f.block);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast ImplItemFn) {
        visit::visit_impl_item_fn(self, f);
        self.add(&f.sig, &f.block);
    }

    fn visit_trait_item_fn(&mut self, f: &'ast TraitItemFn) {
        visit::visit_trait_item_fn(self, f);
        if let Some(block) = &f.default {
            self.add(&f.sig, block);
        }
    }
}

/// Adds up the score of one function.
#[derive(Default)]
struct Score {
    total: usize,
    /// How many branches, loops and closures the current code is inside of.
    depth: usize,
}

impl Score {
    /// A branch or a loop: one, and one for each level around it.
    fn branch(&mut self) {
        self.total += 1 + self.depth;
    }

    fn nested(&mut self, visit: impl FnOnce(&mut Self)) {
        self.depth += 1;
        visit(self);
        self.depth -= 1;
    }

    /// The parts of an `if`. An `else if` continues the chain, so it costs one
    /// and is no level deeper.
    fn if_chain(&mut self, branch: &syn::ExprIf) {
        self.visit_expr(&branch.cond);
        self.nested(|s| s.visit_block(&branch.then_branch));
        let Some((_, other)) = &branch.else_branch else {
            return;
        };
        self.total += 1;
        match &**other {
            Expr::If(next) => self.if_chain(next),
            last => self.nested(|s| s.visit_expr(last)),
        }
    }
}

impl<'ast> Visit<'ast> for Score {
    /// A function inside a function has a score of its own.
    fn visit_item(&mut self, _: &'ast syn::Item) {}

    fn visit_expr_if(&mut self, e: &'ast syn::ExprIf) {
        self.branch();
        self.if_chain(e);
    }

    fn visit_expr_match(&mut self, e: &'ast syn::ExprMatch) {
        self.branch();
        self.visit_expr(&e.expr);
        self.nested(|s| e.arms.iter().for_each(|arm| s.visit_arm(arm)));
    }

    fn visit_expr_while(&mut self, e: &'ast syn::ExprWhile) {
        self.branch();
        self.visit_expr(&e.cond);
        self.nested(|s| s.visit_block(&e.body));
    }

    fn visit_expr_for_loop(&mut self, e: &'ast syn::ExprForLoop) {
        self.branch();
        self.visit_expr(&e.expr);
        self.nested(|s| s.visit_block(&e.body));
    }

    fn visit_expr_loop(&mut self, e: &'ast syn::ExprLoop) {
        self.branch();
        self.nested(|s| s.visit_block(&e.body));
    }

    fn visit_expr_closure(&mut self, e: &'ast syn::ExprClosure) {
        self.nested(|s| s.visit_expr(&e.body));
    }

    fn visit_expr_break(&mut self, e: &'ast syn::ExprBreak) {
        self.total += usize::from(e.label.is_some());
        visit::visit_expr_break(self, e);
    }

    fn visit_expr_continue(&mut self, e: &'ast syn::ExprContinue) {
        self.total += usize::from(e.label.is_some());
    }

    fn visit_expr_binary(&mut self, e: &'ast syn::ExprBinary) {
        // `a && b && c` is `(a && b) && c`: only the start of the run counts.
        let continues = matches!(&*e.left, Expr::Binary(left) if same_logic(&left.op, &e.op));
        let logic = matches!(e.op, BinOp::And(_) | BinOp::Or(_));
        self.total += usize::from(logic && !continues);
        visit::visit_expr_binary(self, e);
    }
}

fn same_logic(a: &BinOp, b: &BinOp) -> bool {
    matches!(
        (a, b),
        (BinOp::And(_), BinOp::And(_)) | (BinOp::Or(_), BinOp::Or(_))
    )
}
