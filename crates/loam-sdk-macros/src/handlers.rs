//! `#[loam::handlers]`: finds the handler methods of an impl block and
//! writes the dispatch of the plugin.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    Attribute, Error, FnArg, ImplItem, ImplItemFn, ItemImpl, LitStr, Result, Type, parse::Parser,
};

use crate::manifest::{self, Manifest};

mod command;
mod dispatch;
use dispatch::{Marked, Role, impls};

const PLAIN: [&str; 9] = [
    "tick",
    "message",
    "start",
    "save",
    "restore",
    "merge_out",
    "merge_in",
    "split_out",
    "split_in",
];

/// The plain methods that are hooks of the `scoped-plugin` world.
const HOOKS: [&str; 6] = [
    "save",
    "restore",
    "merge_out",
    "merge_in",
    "split_out",
    "split_in",
];

/// Whether the attribute is `#[loam::name]`.
fn is_loam(attr: &Attribute, name: &str) -> bool {
    let segments = &attr.path().segments;
    segments.len() == 2 && segments[0].ident == "loam" && segments[1].ident == name
}

fn role(attr: &Attribute) -> Result<Option<Role>> {
    let Some(ident) = attr.path().segments.last().map(|s| s.ident.to_string()) else {
        return Ok(None);
    };
    let is_loam = attr.path().segments.len() == 2 && attr.path().segments[0].ident == "loam";
    if !is_loam {
        return Ok(None);
    }
    Ok(match ident.as_str() {
        "on" => Some(Role::Decide(attr.parse_args()?)),
        "react" => Some(Role::React(attr.parse_args()?)),
        "on_world" => Some(Role::World(attr.parse_args()?)),
        other => PLAIN.iter().find(|p| **p == other).map(|p| Role::Plain(p)),
    })
}

/// The type of the event argument: the second typed argument, without `&`.
fn event_type(f: &ImplItemFn) -> Result<Type> {
    let ty = f
        .sig
        .inputs
        .iter()
        .filter_map(|a| match a {
            FnArg::Typed(t) => Some(&*t.ty),
            FnArg::Receiver(_) => None,
        })
        .nth(1)
        .ok_or_else(|| {
            Error::new_spanned(
                &f.sig,
                "a handler takes `(&mut self, ctx: &mut Ctx, event: &Event)`",
            )
        })?;
    match ty {
        Type::Reference(r) => Ok((*r.elem).clone()),
        other => Ok(other.clone()),
    }
}

fn check_subscribed(manifest: &Manifest, id: Option<&str>, event: &LitStr) -> Result<()> {
    let plugin = manifest.plugin(id)?;
    let have = manifest::subscribed(plugin);
    if have.iter().any(|e| *e == event.value()) {
        return Ok(());
    }
    Err(Error::new(
        event.span(),
        format!(
            "the handler is for `{}`, but loam.toml does not subscribe plugin `{}` to it; add [plugin.events.\"{}\"]",
            event.value(),
            manifest::id_of(plugin),
            event.value()
        ),
    ))
}

pub fn expand(args: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let mut id = None;
    if !args.is_empty() {
        syn::meta::parser(|m| {
            if m.path.is_ident("id") {
                id = Some(m.value()?.parse::<LitStr>()?.value());
                Ok(())
            } else {
                Err(m.error("the only argument is id = \"vendor:name\""))
            }
        })
        .parse2(args)?;
    }
    let mut imp: ItemImpl = syn::parse2(item)?;
    let manifest = Manifest::load()?;
    let mut marked = Vec::new();
    let mut commands = Vec::new();
    let mut errors: Option<Error> = None;
    let mut fail = |e: Error| match &mut errors {
        Some(all) => all.combine(e),
        none => *none = Some(e),
    };
    for it in &mut imp.items {
        let ImplItem::Fn(f) = it else { continue };
        let mut found = None;
        let mut keep = Vec::new();
        let (mine, attrs): (Vec<_>, Vec<_>) = std::mem::take(&mut f.attrs)
            .into_iter()
            .partition(|a| is_loam(a, "command"));
        f.attrs = attrs;
        for a in &mine {
            match command::read(a, f) {
                Ok(c) => commands.push(c),
                Err(e) => fail(e),
            }
        }
        for a in std::mem::take(&mut f.attrs) {
            match role(&a)? {
                Some(r) if found.is_none() => found = Some(r),
                Some(_) => {
                    return Err(Error::new_spanned(
                        &a,
                        "one handler attribute for each method",
                    ));
                }
                None => keep.push(a),
            }
        }
        f.attrs = keep;
        let Some(role) = found else { continue };
        let event = match &role {
            Role::Decide(e) | Role::React(e) | Role::World(e) => {
                if let Err(e) = check_subscribed(&manifest, id.as_deref(), e) {
                    fail(e);
                }
                match event_type(f) {
                    Ok(t) => Some(t),
                    Err(e) => {
                        fail(e);
                        continue;
                    }
                }
            }
            Role::Plain(_) => None,
        };
        marked.push(Marked {
            name: f.sig.ident.clone(),
            role,
            event,
        });
    }
    if let Err(e) = command::no_duplicates(&commands) {
        fail(e);
    }
    let lines: Vec<TokenStream> = if commands.is_empty() {
        Vec::new()
    } else {
        let plugin = manifest::id_of(manifest.plugin(id.as_deref())?);
        commands
            .iter()
            .map(|c| command::section_line(&plugin, c))
            .collect()
    };
    let needs_commands = (!commands.is_empty()).then(|| quote!(::loam::__require_commands!();));
    let self_ty = &imp.self_ty;
    // After an error the plugin still gets its traits, so that the error is the only one.
    let errors = errors.map(Error::into_compile_error);
    let marked = if errors.is_some() { Vec::new() } else { marked };
    let commands = if errors.is_some() {
        Vec::new()
    } else {
        commands
    };
    let (handlers, state, region) = impls(&marked, &commands);
    // Without the scoped world these methods are never called.
    let needs_hooks = marked
        .iter()
        .any(|m| matches!(m.role, Role::Plain(n) if HOOKS.contains(&n)))
        .then(|| quote!(::loam::__require_hooks!();));
    Ok(quote! {
        #errors
        #needs_hooks
        #needs_commands
        #(#lines)*
        #imp

        impl ::loam::plugin::Handlers for #self_ty { #handlers }
        impl ::loam::hooks::StateHooks for #self_ty { #state }
        impl ::loam::hooks::RegionHooks for #self_ty { #region }
    })
}
