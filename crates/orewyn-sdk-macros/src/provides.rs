//! `#[orewyn::provides("vendor:pkg/iface@1.0")]`: the plugin implements a contract.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, FnArg, ImplItem, ItemImpl, LitStr, Pat, Result};

use crate::manifest::{self, Manifest};

/// `vendor:pkg/iface@1.0` as `(vendor, pkg, iface, "vendor:pkg/iface")`.
pub fn split(spec: &LitStr) -> Result<(String, String, String, String)> {
    let value = spec.value();
    let bare = value.split('@').next().unwrap_or_default();
    let parsed = bare.split_once(':').and_then(|(ns, rest)| {
        let (pkg, iface) = rest.split_once('/')?;
        Some((ns.to_owned(), pkg.to_owned(), iface.to_owned()))
    });
    parsed
        .map(|(a, b, c)| (a, b, c, bare.to_owned()))
        .ok_or_else(|| {
            Error::new(
                spec.span(),
                "write the contract as \"vendor:package/interface@1.0\"",
            )
        })
}

fn rust_name(s: &str) -> syn::Ident {
    syn::Ident::new(&s.replace('-', "_"), proc_macro2::Span::call_site())
}

pub fn expand(args: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let spec: LitStr = syn::parse2(args)?;
    let (ns, pkg, iface, bare) = split(&spec)?;
    let imp: ItemImpl = syn::parse2(item)?;
    let manifest = Manifest::load()?;
    let provided = manifest
        .all()
        .iter()
        .any(|p| manifest::provided(p).contains(&bare));
    if !provided {
        return Err(Error::new(
            spec.span(),
            format!("orewyn.toml does not provide `{bare}`; add it to [plugin.provides]"),
        ));
    }
    let (ns, pkg, iface) = (rust_name(&ns), rust_name(&pkg), rust_name(&iface));
    let self_ty = &imp.self_ty;
    let mut forwards = Vec::new();
    for it in &imp.items {
        let ImplItem::Fn(f) = it else { continue };
        let name = &f.sig.ident;
        let ret = &f.sig.output;
        let mut params = Vec::new();
        let mut args = Vec::new();
        // The first typed argument may be `ctx: &mut Ctx`; the others are the contract's own.
        for (i, a) in f.sig.inputs.iter().enumerate() {
            let FnArg::Typed(t) = a else { continue };
            let Pat::Ident(p) = &*t.pat else {
                return Err(Error::new_spanned(&t.pat, "name every argument"));
            };
            if i == 1 && quote!(#t).to_string().contains("Ctx") {
                args.push(quote!(ctx));
            } else {
                params.push(quote!(#t));
                let n = &p.ident;
                args.push(quote!(#n));
            }
        }
        forwards.push(quote! {
            fn #name(#(#params),*) #ret {
                ::orewyn::rt::with_plugin::<#self_ty, _>(|p, ctx| { let _ = &ctx; p.#name(#(#args),*) })
                    .and_then(::core::convert::identity)
            }
        });
    }
    Ok(quote! {
        #imp

        impl ::orewyn::world::exports::#ns::#pkg::#iface::Guest for __OrewynExports {
            #(#forwards)*
        }
    })
}
