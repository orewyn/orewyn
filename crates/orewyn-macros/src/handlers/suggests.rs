//! `#[orewyn::suggests]`: the methods that complete an argument of a command,
//! and the reaction that calls them.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Error, ImplItemFn, LitStr, Result, Token};

use super::command::CommandMethod;

/// The `#[orewyn::suggests("pattern", "argument")]` of a method.
pub(super) struct Suggests {
    pattern: LitStr,
    argument: LitStr,
    method: syn::Ident,
}

/// Reads the attribute of a method that completes an argument.
pub(super) fn read(attr: &Attribute, f: &ImplItemFn) -> Result<Suggests> {
    let (pattern, argument) = attr.parse_args_with(|input: syn::parse::ParseStream<'_>| {
        let pattern: LitStr = input.parse()?;
        input.parse::<Token![,]>()?;
        Ok((pattern, input.parse::<LitStr>()?))
    })?;
    Ok(Suggests {
        pattern,
        argument,
        method: f.sig.ident.clone(),
    })
}

fn one_line(pattern: &str) -> String {
    pattern.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Gives each suggester to the command of its pattern.
pub(super) fn attach(commands: &mut [CommandMethod], suggests: Vec<Suggests>) -> Result<()> {
    for s in suggests {
        let (pattern, argument) = (one_line(&s.pattern.value()), s.argument.value());
        let Some(command) = commands.iter_mut().find(|c| c.pattern == pattern) else {
            let message = format!("no method of this block is the command `{pattern}`");
            return Err(Error::new(s.pattern.span(), message));
        };
        if !command.args.iter().any(|a| a.name == argument) {
            let message = format!("`{pattern}` has no argument `{argument}`");
            return Err(Error::new(s.argument.span(), message));
        }
        if command.suggesters.iter().any(|(_, a)| *a == argument) {
            let message = format!("two methods complete `{argument}` of `{pattern}`");
            return Err(Error::new(s.argument.span(), message));
        }
        command.suggesters.push((s.method, argument));
    }
    Ok(())
}

/// The reactions that call the methods which complete arguments. Empty when there is no such
/// method.
pub(super) fn dispatch(commands: &[CommandMethod]) -> Option<TokenStream> {
    let arms: Vec<_> = commands
        .iter()
        .flat_map(|c| {
            let patterns = c.patterns();
            c.suggesters.iter().map(move |(method, argument)| {
                quote! {
                    (#(#patterns)|*, #argument) => {
                        let words = self.#method(ctx, &r.event);
                        // Without the grant there is nobody to tell.
                        let _ = ctx.suggest(r.event.ticket, &words);
                    }
                }
            })
        })
        .collect();
    (!arms.is_empty()).then(|| {
        quote! {
            if let Some(r) = reaction.typed::<::orewyn::events::PlayerCommandSuggest>() {
                match (r.event.pattern.as_str(), r.event.argument.as_str()) {
                    #(#arms)*
                    _ => {}
                }
            }
        }
    })
}
