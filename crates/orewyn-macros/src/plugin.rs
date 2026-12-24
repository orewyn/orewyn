//! `#[orewyn::plugin]`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, ItemStruct, LitStr, Result, parse::Parser};

use crate::manifest::{self, Manifest};

/// Parses `id = "..."` of the attribute.
fn id_arg(args: TokenStream) -> Result<Option<String>> {
    if args.is_empty() {
        return Ok(None);
    }
    let mut id = None;
    syn::meta::parser(|meta| {
        if meta.path.is_ident("id") {
            id = Some(meta.value()?.parse::<LitStr>()?.value());
            Ok(())
        } else {
            Err(meta.error("the only argument is id = \"vendor:name\""))
        }
    })
    .parse2(args)?;
    Ok(id)
}

pub fn expand(args: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let id = id_arg(args)?;
    let item: ItemStruct = syn::parse2(item)?;
    let manifest = Manifest::load()?;
    let plugin = manifest.plugin(id.as_deref())?;
    let id = manifest::id_of(plugin);
    if id.is_empty() {
        return Err(Error::new_spanned(
            &item,
            "the [[plugin]] table of orewyn.toml has no id",
        ));
    }
    let name = &item.ident;
    let reads = manifest::reads(plugin);
    let contracts = manifest::required(plugin);
    let path = manifest.path.display().to_string();
    // A crate of one plugin exports it here; a crate of several calls `orewyn::export!`.
    let export = (manifest.all().len() == 1).then(|| quote! { ::orewyn::export!(#name); });
    let has_default = item
        .attrs
        .iter()
        .any(|a| a.path().is_ident("derive") && quote!(#a).to_string().contains("Default"));
    let derive = (!has_default).then(|| quote! { #[derive(Default)] });
    Ok(quote! {
        #derive
        #item

        // Cargo rebuilds the crate when the manifest changes.
        const _: &[u8] = include_bytes!(#path);

        impl ::orewyn::plugin::Plugin for #name {
            const ID: &'static str = #id;
        }

        impl ::orewyn::manifest::Declared for #name {
            const READS: &'static [&'static str] = &[#(#reads),*];
            const CONTRACTS: &'static [&'static str] = &[#(#contracts),*];
        }

        #export
    })
}
