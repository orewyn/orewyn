//! The direct calls of a file, read from its tokens, so that the body of a macro such as
//! `tokio::select!` counts too.

use std::collections::BTreeSet;

use proc_macro2::{Delimiter, Ident, TokenStream, TokenTree};

/// The calls that read the time or wait for it, by the last two parts of their path.
const CALLS: [(&str, &str); 5] = [
    ("Instant", "now"),
    ("SystemTime", "now"),
    ("thread", "sleep"),
    ("time", "sleep"),
    ("time", "sleep_until"),
];

/// The modules whose sleeps an import brings in under their own name.
const MODULES: [&str; 2] = ["thread", "time"];

/// The lines of the direct calls in `text`, one for each call.
pub(super) fn lines(text: &str) -> syn::Result<Vec<usize>> {
    let tokens: TokenStream = syn::parse_str(text)?;
    let mut found = Vec::new();
    let mut imported = BTreeSet::new();
    paths(tokens.clone(), &mut found, &mut imported);
    bare(tokens, &imported, &mut found);
    found.sort_unstable();
    Ok(found)
}

fn line(ident: &Ident) -> usize {
    ident.span().start().line
}

/// Finds `a::b` and `.elapsed()`, and the sleeps that `a::{..}` imports.
fn paths(tokens: TokenStream, found: &mut Vec<usize>, imported: &mut BTreeSet<String>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    for (at, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Group(group) => paths(group.stream(), found, imported),
            TokenTree::Ident(first) if colons(&tokens, at + 1) => {
                after(first, tokens.get(at + 3), found, imported);
            }
            TokenTree::Ident(name) if *name == "elapsed" && method_without_input(&tokens, at) => {
                found.push(line(name));
            }
            _ => {}
        }
    }
}

/// Reads what follows `module::`: one name, or the braces of an import.
fn after(
    module: &Ident,
    next: Option<&TokenTree>,
    found: &mut Vec<usize>,
    imported: &mut BTreeSet<String>,
) {
    let names: Vec<Ident> = match next {
        Some(TokenTree::Ident(name)) => vec![name.clone()],
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => group
            .stream()
            .into_iter()
            .filter_map(|token| match token {
                TokenTree::Ident(name) => Some(name),
                _ => None,
            })
            .collect(),
        _ => return,
    };
    let module = module.to_string();
    for ident in names {
        let name = ident.to_string();
        if CALLS.contains(&(module.as_str(), name.as_str())) {
            found.push(line(&ident));
            if MODULES.contains(&module.as_str()) {
                imported.insert(name);
            }
        }
    }
}

/// Finds the calls of an imported sleep under its own name.
fn bare(tokens: TokenStream, imported: &BTreeSet<String>, found: &mut Vec<usize>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    for (at, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Group(group) => bare(group.stream(), imported, found),
            TokenTree::Ident(name)
                if imported.contains(&name.to_string())
                    && is_group(tokens.get(at + 1), Delimiter::Parenthesis)
                    && !follows_a_path(&tokens, at) =>
            {
                found.push(line(name));
            }
            _ => {}
        }
    }
}

fn is_punct(token: Option<&TokenTree>, c: char) -> bool {
    matches!(token, Some(TokenTree::Punct(p)) if p.as_char() == c)
}

fn is_group(token: Option<&TokenTree>, delimiter: Delimiter) -> bool {
    matches!(token, Some(TokenTree::Group(g)) if g.delimiter() == delimiter)
}

fn colons(tokens: &[TokenTree], at: usize) -> bool {
    is_punct(tokens.get(at), ':') && is_punct(tokens.get(at + 1), ':')
}

fn method_without_input(tokens: &[TokenTree], at: usize) -> bool {
    let empty = matches!(tokens.get(at + 1), Some(TokenTree::Group(g))
        if g.delimiter() == Delimiter::Parenthesis && g.stream().is_empty());
    empty && at > 0 && is_punct(tokens.get(at - 1), '.')
}

/// Whether the name at `at` is a method, the end of a path or the name of a new function.
fn follows_a_path(tokens: &[TokenTree], at: usize) -> bool {
    let Some(before) = at.checked_sub(1).and_then(|i| tokens.get(i)) else {
        return false;
    };
    match before {
        TokenTree::Punct(p) => p.as_char() == '.' || p.as_char() == ':',
        TokenTree::Ident(word) => *word == "fn",
        _ => false,
    }
}
