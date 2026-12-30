//! What the ratchets count. Tokens have no comments, and the text of a string is
//! one token, so only code counts.

use proc_macro2::{Delimiter, TokenStream, TokenTree};

/// The uses of the keyword `unsafe`.
pub(super) fn unsafe_code(tokens: TokenStream) -> usize {
    sum(tokens, &|rest| {
        usize::from(matches!(rest, [TokenTree::Ident(word), ..] if word == "unsafe"))
    })
}

/// The `allow`s of attributes, also those inside a `cfg_attr`.
pub(super) fn allows(tokens: TokenStream) -> usize {
    sum(tokens, &|rest| match rest {
        [TokenTree::Punct(hash), tail @ ..] if hash.as_char() == '#' => {
            attribute(tail).map_or(0, in_attribute)
        }
        _ => 0,
    })
}

/// The `map_err(|_| ...)`, which drop the error that they replace.
pub(super) fn dropped_errors(tokens: TokenStream) -> usize {
    sum(tokens, &|rest| match rest {
        [TokenTree::Ident(word), TokenTree::Group(call), ..] if word == "map_err" => {
            let start: String = call
                .stream()
                .into_iter()
                .take(3)
                .map(|token| token.to_string())
                .collect();
            usize::from(start == "|_|")
        }
        _ => 0,
    })
}

/// The inside of the attribute that follows a `#`, also of a whole file.
fn attribute(rest: &[TokenTree]) -> Option<TokenStream> {
    let rest = match rest {
        [TokenTree::Punct(bang), tail @ ..] if bang.as_char() == '!' => tail,
        other => other,
    };
    match rest.first() {
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Bracket => {
            Some(group.stream())
        }
        _ => None,
    }
}

fn in_attribute(tokens: TokenStream) -> usize {
    sum(tokens, &|rest| {
        usize::from(matches!(
            rest,
            [TokenTree::Ident(word), TokenTree::Group(_), ..] if word == "allow"
        ))
    })
}

/// Adds up `at` for every position of the tokens and of the groups inside them.
pub(super) fn sum(tokens: TokenStream, at: &dyn Fn(&[TokenTree]) -> usize) -> usize {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut total = 0;
    for (index, token) in tokens.iter().enumerate() {
        total += tokens.get(index..).map_or(0, at);
        if let TokenTree::Group(group) = token {
            total += sum(group.stream(), at);
        }
    }
    total
}
