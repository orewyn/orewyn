//! `loam::contract!("vendor:pkg/iface@1.0")`: the typed calls of a contract.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, LitStr, Result};

use crate::manifest::{self, Manifest};
use crate::provides::split;

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let spec: LitStr = syn::parse2(input)?;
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
                "the code calls the contract `{bare}`, but loam.toml does not require it; add it to [plugin.requires] or [plugin.optional]"
            ),
        ));
    }
    let fix = |s: &str| syn::Ident::new(&s.replace('-', "_"), proc_macro2::Span::call_site());
    let (ns, pkg, name) = (fix(&ns), fix(&pkg), fix(&iface));
    Ok(quote! {
        #[allow(unused_imports)]
        use ::loam::world::#ns::#pkg::#name;
    })
}
