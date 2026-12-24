//! `orewyn::contract!("vendor:pkg/iface@1.0")`: the typed calls of a contract.

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Error, LitStr, Result, Token};

use crate::manifest::{self, Manifest};
use crate::provides::split;

/// The contract and, after `as`, the name of its module in the plugin.
struct Input {
    spec: LitStr,
    alias: Option<syn::Ident>,
}

impl Parse for Input {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let spec = input.parse()?;
        let alias = if input.peek(Token![as]) {
            input.parse::<Token![as]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        Ok(Self { spec, alias })
    }
}

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let Input { spec, alias } = syn::parse2(input)?;
    let (ns, pkg, iface, bare) = split(&spec)?;
    let manifest = Manifest::load()?;
    let declared = manifest
        .all()
        .iter()
        .any(|p| manifest::required(p).contains(&bare) || manifest::provided(p).contains(&bare));
    if !declared {
        return Err(Error::new(
            spec.span(),
            format!(
                "the code calls the contract `{bare}`, but orewyn.toml does not require it; add it to [plugin.requires] or [plugin.optional]"
            ),
        ));
    }
    let fix = |s: &str| syn::Ident::new(&s.replace('-', "_"), proc_macro2::Span::call_site());
    let (ns, pkg, name) = (fix(&ns), fix(&pkg), fix(&iface));
    // Two contracts can have the same interface name (`api`): `as` gives one another name.
    let bind = alias.map_or_else(|| quote!(), |a| quote!(as #a));
    Ok(quote! {
        #[allow(unused_imports)]
        use ::orewyn::world::#ns::#pkg::#name #bind;
    })
}
