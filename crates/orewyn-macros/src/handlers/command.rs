//! `#[orewyn::command]`: the arguments of the attribute, the line it leaves in
//! the `orewyn:commands` section and the call of the method.

use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use syn::{Attribute, Error, Expr, ImplItemFn, Lit, LitInt, LitStr, Meta, Result, Token};

/// One `#[orewyn::command]` method.
pub(super) struct CommandMethod {
    pub(super) name: syn::Ident,
    /// The pattern, one space between its words.
    pattern: String,
    level: u8,
    permission: Option<String>,
    description: String,
    needs_player: bool,
    /// The marker in `orewyn::cmd::kind` of each argument.
    kinds: Vec<&'static str>,
}

/// The attribute's own arguments.
struct Args {
    pattern: LitStr,
    level: u8,
    permission: Option<String>,
    description: Option<String>,
    needs_player: bool,
}

fn parse_args(attr: &Attribute) -> Result<Args> {
    attr.parse_args_with(|input: syn::parse::ParseStream<'_>| {
        let mut args = Args {
            pattern: input.parse()?,
            level: 0,
            permission: None,
            description: None,
            needs_player: false,
        };
        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let key: syn::Ident = input.parse()?;
            if key == "needs_player" {
                args.needs_player = true;
                continue;
            }
            input.parse::<Token![=]>()?;
            if key == "level" {
                let n: LitInt = input.parse()?;
                args.level = n.base10_parse()?;
                if args.level > 4 {
                    return Err(Error::new(n.span(), "a level is 0 to 4"));
                }
            } else if key == "permission" {
                args.permission = Some(input.parse::<LitStr>()?.value());
            } else if key == "description" {
                args.description = Some(input.parse::<LitStr>()?.value());
            } else {
                let message =
                    "the keys are `level`, `permission`, `description` and `needs_player`";
                return Err(Error::new(key.span(), message));
            }
        }
        Ok(args)
    })
}

/// The first line of the doc comment.
fn doc_line(attrs: &[Attribute]) -> String {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("doc"))
        .find_map(|a| match &a.meta {
            Meta::NameValue(n) => match &n.value {
                Expr::Lit(l) => match &l.lit {
                    Lit::Str(s) => Some(s.value().trim().to_owned()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_default()
}

/// The marker for a kind of the command grammar.
fn marker(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "word" | "text" => "Str",
        "bool" => "Bool",
        "player" => "Player",
        "players" => "Players",
        "position" => "Position",
        "int" => "Int",
        k if k.starts_with("int(") => "Int",
        k if k.contains('|') => "Str",
        _ => return None,
    })
}

/// The markers of the `<name:kind>` parts of a pattern. The instance checks
/// the rest of the grammar when it reads the package.
fn kinds(pattern: &LitStr) -> Result<Vec<&'static str>> {
    let value = pattern.value();
    let fail = |m: String| Error::new(pattern.span(), m);
    if value
        .split_whitespace()
        .next()
        .is_none_or(|w| w.starts_with('<'))
    {
        return Err(fail("a command pattern starts with its name".to_owned()));
    }
    value
        .split_whitespace()
        .filter(|w| w.starts_with('<'))
        .map(|w| {
            w.strip_prefix('<')
                .and_then(|w| w.strip_suffix('>'))
                .and_then(|w| w.split_once(':'))
                .and_then(|(_, kind)| marker(kind))
                .ok_or_else(|| fail(format!("`{w}` is not `<name:kind>`")))
        })
        .collect()
}

/// Reads the attribute of a method and checks the method against it.
pub(super) fn read(attr: &Attribute, f: &ImplItemFn) -> Result<CommandMethod> {
    let args = parse_args(attr)?;
    let kinds = kinds(&args.pattern)?;
    let typed = f
        .sig
        .inputs
        .iter()
        .filter(|a| matches!(a, syn::FnArg::Typed(_)))
        .count();
    if typed != kinds.len() + 2 {
        return Err(Error::new_spanned(
            &f.sig,
            format!(
                "a command takes `(&mut self, ctx: &mut Ctx, cmd: &Command)` and then one parameter for each of the {} arguments of its pattern",
                kinds.len()
            ),
        ));
    }
    Ok(CommandMethod {
        name: f.sig.ident.clone(),
        pattern: args
            .pattern
            .value()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        level: args.level,
        permission: args.permission,
        description: args.description.unwrap_or_else(|| doc_line(&f.attrs)),
        needs_player: args.needs_player,
        kinds,
    })
}

/// Fails for a second method with the pattern of a first one.
pub(super) fn no_duplicates(commands: &[CommandMethod]) -> Result<()> {
    for (i, c) in commands.iter().enumerate() {
        if commands.iter().take(i).any(|o| o.pattern == c.pattern) {
            return Err(Error::new(
                c.name.span(),
                format!("two methods have the command `{}`", c.pattern),
            ));
        }
    }
    Ok(())
}

/// The static that carries a command into the package.
pub(super) fn section_line(plugin: &str, c: &CommandMethod) -> TokenStream {
    let mut line = serde_json::json!({
        "plugin": plugin,
        "syntax": c.pattern,
        "level": c.level,
        "permission": c.permission,
        "description": c.description,
        "needs_player": c.needs_player,
    })
    .to_string();
    line.push('\n');
    let len = line.len();
    let bytes = Literal::byte_string(line.as_bytes());
    quote! {
        // Only a plugin component has the section; a native test build has not.
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            #[used]
            #[unsafe(link_section = "orewyn:commands")]
            static COMMAND: [u8; #len] = *#bytes;
        };
    }
}

/// The reaction that calls the method of the pattern that matched.
pub(super) fn dispatch(commands: &[CommandMethod]) -> TokenStream {
    let arms = commands.iter().map(|c| {
        let (name, pattern) = (&c.name, &c.pattern);
        let vars: Vec<_> = (0..c.kinds.len()).map(|i| format_ident!("a{i}")).collect();
        let values = c.kinds.iter().enumerate().map(|(i, k)| {
            let kind = format_ident!("{k}");
            quote!(::orewyn::cmd::__arg::<::orewyn::cmd::kind::#kind, _>(&call.args, #i))
        });
        let call = quote! {
            let out = self.#name(ctx, &cmd #(, #vars)*);
            if let Some(message) = ::orewyn::cmd::IntoReply::into_reply(out) {
                cmd.reply(ctx, message);
            }
        };
        if vars.is_empty() {
            quote!(#pattern => { #call })
        } else {
            quote! {
                #pattern => {
                    if let (#(::core::option::Option::Some(#vars),)*) = (#(#values,)*) { #call }
                }
            }
        }
    });
    quote! {
        if let Some(r) = reaction.typed::<::orewyn::events::PlayerCommand>()
            && let Some(call) = &r.event.call
        {
            let cmd = ::orewyn::cmd::Command::__of(&r.event);
            match call.pattern.as_str() {
                #(#arms)*
                _ => {}
            }
        }
    }
}
