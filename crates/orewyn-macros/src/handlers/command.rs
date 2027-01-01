//! `#[orewyn::command]`: the arguments of the attribute, the line it leaves in
//! the `orewyn:commands` section and the call of the method.

use super::arguments::{Argument, arguments};
use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use syn::{Attribute, Error, Expr, ImplItemFn, Lit, LitInt, LitStr, Meta, Result, Token};

/// One `#[orewyn::command]` method.
pub(super) struct CommandMethod {
    pub(super) name: syn::Ident,
    /// The pattern, one space between its words.
    pub(super) pattern: String,
    /// Other names that run it.
    aliases: Vec<String>,
    level: u8,
    permission: Option<String>,
    description: String,
    needs_player: bool,
    /// The name and marker in `orewyn::cmd::kind` of each argument.
    pub(super) args: Vec<Argument>,
    /// The methods that complete arguments, with the argument of each.
    pub(super) suggesters: Vec<(syn::Ident, String)>,
}

/// The attribute's own arguments.
struct Args {
    pattern: LitStr,
    aliases: Vec<String>,
    level: u8,
    permission: Option<String>,
    description: Option<String>,
    needs_player: bool,
}

fn parse_args(attr: &Attribute) -> Result<Args> {
    attr.parse_args_with(|input: syn::parse::ParseStream<'_>| {
        let mut args = Args {
            pattern: input.parse()?,
            aliases: Vec::new(),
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
            } else if key == "alias" {
                args.aliases.push(input.parse::<LitStr>()?.value());
            } else if key == "description" {
                args.description = Some(input.parse::<LitStr>()?.value());
            } else {
                let message =
                    "the keys are `level`, `permission`, `description`, `alias` and `needs_player`";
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

/// Reads the attribute of a method and checks the method against it.
pub(super) fn read(attr: &Attribute, f: &ImplItemFn) -> Result<CommandMethod> {
    let args = parse_args(attr)?;
    let arguments = arguments(&args.pattern)?;
    let typed = f
        .sig
        .inputs
        .iter()
        .filter(|a| matches!(a, syn::FnArg::Typed(_)))
        .count();
    if typed != arguments.len() + 2 {
        return Err(Error::new_spanned(
            &f.sig,
            format!(
                "a command takes `(&mut self, ctx: &mut Ctx, cmd: &Command)` and then one parameter for each of the {} arguments of its pattern",
                arguments.len()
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
        aliases: args.aliases,
        level: args.level,
        permission: args.permission,
        description: args.description.unwrap_or_else(|| doc_line(&f.attrs)),
        needs_player: args.needs_player,
        args: arguments,
        suggesters: Vec::new(),
    })
}

impl CommandMethod {
    /// The pattern, then the pattern under each alias.
    pub(super) fn patterns(&self) -> Vec<String> {
        let rest = self.pattern.split_once(' ').map(|(_, rest)| rest);
        let renamed = self.aliases.iter().map(|alias| match rest {
            Some(rest) => format!("{alias} {rest}"),
            None => alias.clone(),
        });
        std::iter::once(self.pattern.clone())
            .chain(renamed)
            .collect()
    }
}

/// Fails for a second method with the pattern of a first one.
pub(super) fn no_duplicates(commands: &[CommandMethod]) -> Result<()> {
    let mut seen = std::collections::BTreeSet::new();
    for c in commands {
        for pattern in c.patterns() {
            if !seen.insert(pattern.clone()) {
                return Err(Error::new(
                    c.name.span(),
                    format!("two methods have the command `{pattern}`"),
                ));
            }
        }
    }
    Ok(())
}

/// The static that carries a command into the package.
pub(super) fn section_lines(plugin: &str, c: &CommandMethod) -> TokenStream {
    let lines = c.patterns().into_iter();
    lines
        .map(|pattern| section_line(plugin, c, &pattern))
        .collect()
}

fn section_line(plugin: &str, c: &CommandMethod, pattern: &str) -> TokenStream {
    let name = |p: &str| p.split(' ').next().unwrap_or_default().to_owned();
    let (own, written) = (name(&c.pattern), name(pattern));
    let mut line = serde_json::json!({
        "plugin": plugin,
        "syntax": pattern,
        "level": c.level,
        "permission": c.permission,
        "description": c.description,
        "needs_player": c.needs_player,
        "suggests": c.suggesters.iter().map(|(_, a)| a).collect::<Vec<_>>(),
        "alias_of": (own != written).then_some(own),
    })
    .to_string();
    line.push('\n');
    section("orewyn:commands", &line)
}

/// A static that puts `line` into a custom section of the plugin's module.
pub(super) fn section(name: &str, line: &str) -> TokenStream {
    let len = line.len();
    let bytes = Literal::byte_string(line.as_bytes());
    quote! {
        // Only a plugin component has the section; a native test build has not.
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            #[used]
            #[unsafe(link_section = #name)]
            static LINE: [u8; #len] = *#bytes;
        };
    }
}

/// The reaction that calls the method of the pattern that matched.
pub(super) fn dispatch(commands: &[CommandMethod]) -> TokenStream {
    let arms = commands.iter().map(|c| {
        let (name, patterns) = (&c.name, c.patterns());
        let vars: Vec<_> = (0..c.args.len()).map(|i| format_ident!("a{i}")).collect();
        let values = c.args.iter().enumerate().map(|(i, a)| {
            let kind = format_ident!("{}", a.kind);
            let mut kind = quote!(::orewyn::cmd::kind::#kind);
            if a.optional {
                kind = quote!(::orewyn::cmd::kind::Optional<#kind>);
            }
            quote!(::orewyn::cmd::__arg::<#kind, _>(&call.args, #i))
        });
        let call = quote! {
            let out = self.#name(ctx, &cmd #(, #vars)*);
            cmd.__answer(ctx, out);
        };
        if vars.is_empty() {
            quote!(#(#patterns)|* => { #call })
        } else {
            let refused = c.args.iter().any(|a| a.kind == "Profile").then(|| {
                quote! {
                    else {
                        cmd.__answer(ctx, ::core::result::Result::<(), &str>::Err(
                            "Only one player is allowed",
                        ));
                    }
                }
            });
            quote! {
                #(#patterns)|* => {
                    if let (#(::core::option::Option::Some(#vars),)*) = (#(#values,)*) {
                        #call
                    } #refused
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
