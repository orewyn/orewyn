//! The rules of the SDK's public API, each on the items of one file.

use anyhow::Result;
use quote::ToTokens;
use syn::{
    Fields, FnArg, ImplItem, ImplItemFn, Item, ItemEnum, ItemImpl, ItemStruct, Pat, ReturnType,
    Signature, Type, Visibility,
};

use super::Breach;
use super::words::{KNOWN, LOOSE, RULES, VERBS};

pub(super) fn advice(rule: &str) -> &'static str {
    RULES
        .iter()
        .find(|(name, _)| *name == rule)
        .map_or("", |(_, advice)| advice)
}

/// What breaks a rule in the text of one file.
pub(super) fn breaches(text: &str) -> Result<Vec<Breach>> {
    let mut out = Vec::new();
    items(&syn::parse_file(text)?.items, text, &mut out);
    Ok(out)
}

fn items(list: &[Item], text: &str, out: &mut Vec<Breach>) {
    for item in list {
        match item {
            Item::Mod(m) if m.ident != "tests" => {
                let inner = m.content.as_ref().map_or(&[][..], |(_, items)| items);
                items(inner, text, out);
            }
            Item::Struct(s) if public(&s.vis) => fields(s, out),
            Item::Enum(e) if public(&e.vis) => closed(e, text, out),
            Item::Fn(f) if public(&f.vis) => signature(&f.sig.ident.to_string(), &f.sig, out),
            Item::Impl(i) if i.trait_.is_none() => methods(i, out),
            _ => {}
        }
    }
}

fn public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn fields(s: &ItemStruct, out: &mut Vec<Breach>) {
    let name = s.ident.to_string();
    let Fields::Named(fields) = &s.fields else {
        return;
    };
    for field in fields.named.iter().filter(|f| public(&f.vis)) {
        let Some(ident) = &field.ident else { continue };
        let of = format!("{name}::{ident}");
        value(&of, &ident.to_string(), &field.ty, out);
        let ticket = field.ty.to_token_stream().to_string() == "Ticket";
        if ident == "ticket" && ticket && name != "Answer" {
            breach(&name, "ticket", out);
        }
    }
}

/// The rules on the type of one named value.
fn value(of: &str, name: &str, ty: &Type, out: &mut Vec<Breach>) {
    let ty = ty.to_token_stream().to_string();
    if LOOSE.iter().any(|loose| ty.contains(loose)) {
        breach(of, "position", out);
    }
    if name.ends_with("uuid") && !ty.contains("Uuid") {
        breach(of, "uuid", out);
    }
}

fn closed(e: &ItemEnum, text: &str, out: &mut Vec<Breach>) {
    let grows = e.attrs.iter().any(|a| a.path().is_ident("non_exhaustive"));
    let head = format!("pub enum {}", e.ident);
    let before = text
        .lines()
        .take_while(|l| !l.trim_start().starts_with(&head));
    let above: Vec<&str> = before.collect();
    let reasoned = above
        .iter()
        .rev()
        .take_while(|l| !l.trim().is_empty())
        .any(|l| l.trim_start().starts_with("// closed: "));
    if !grows && !reasoned {
        breach(&e.ident.to_string(), "closed", out);
    }
}

fn methods(i: &ItemImpl, out: &mut Vec<Breach>) {
    let owner = i.self_ty.to_token_stream().to_string();
    // `Handle < 'a >` is a `Handle`.
    let owner = owner.split(' ').next().unwrap_or_default();
    for item in &i.items {
        if let ImplItem::Fn(f) = item
            && public(&f.vis)
            && !hidden(f)
        {
            method(owner, f, out);
        }
    }
}

fn hidden(f: &ImplItemFn) -> bool {
    f.attrs
        .iter()
        .any(|a| a.path().is_ident("doc") && a.to_token_stream().to_string().contains("hidden"))
}

fn method(owner: &str, f: &ImplItemFn, out: &mut Vec<Breach>) {
    let name = f.sig.ident.to_string();
    let of = format!("{owner}::{name}");
    signature(&of, &f.sig, out);
    if owner == "Ctx" {
        shown_text(&of, &f.sig, out);
        context(&of, &name, f, out);
    }
}

/// The parameters of a call that are not `self`, each with its name.
fn parameters(sig: &Signature) -> impl Iterator<Item = (String, &Type)> {
    sig.inputs.iter().filter_map(|arg| match arg {
        FnArg::Typed(arg) => match &*arg.pat {
            Pat::Ident(p) => Some((p.ident.to_string(), &*arg.ty)),
            _ => Some((String::new(), &*arg.ty)),
        },
        FnArg::Receiver(_) => None,
    })
}

/// The rules on the types and the order in the signature of a call.
fn signature(of: &str, sig: &Signature, out: &mut Vec<Breach>) {
    let mut wrong = Vec::new();
    for (position, (name, ty)) in parameters(sig).enumerate() {
        value(of, &name, ty, &mut wrong);
        if name == "viewer" && position > 0 {
            breach(of, "viewer", &mut wrong);
        }
    }
    if let ReturnType::Type(_, ty) = &sig.output {
        value(of, "", ty, &mut wrong);
    }
    wrong.sort();
    wrong.dedup();
    out.extend(wrong);
}

/// A call of `Ctx` that shows a text takes any value that turns into one.
fn shown_text(of: &str, sig: &Signature, out: &mut Vec<Breach>) {
    let parses = sig.ident.to_string().starts_with("parse");
    let narrow = parameters(sig).any(|(name, ty)| {
        let ty = ty.to_token_stream().to_string();
        let shown = name == "text" || name == "reason";
        ty == "& Text" || (ty == "& str" && shown && !parses)
    });
    if narrow {
        breach(of, "text", out);
    }
}

/// The rules on the name and the receiver of a call of `Ctx`.
fn context(of: &str, name: &str, f: &ImplItemFn, out: &mut Vec<Breach>) {
    let everyone = ["_all", "_everyone"].iter().any(|end| name.ends_with(end));
    if everyone && !name.ends_with("_for_all") {
        breach(of, "everyone", out);
    }
    let first = name.split('_').next().unwrap_or(name);
    if VERBS.contains(&first) || KNOWN.contains(&name) {
        return;
    }
    let returns = f.sig.output.to_token_stream().to_string();
    let changes = f.sig.receiver().is_some_and(|r| r.mutability.is_some());
    if returns.contains("Result < ()") {
        breach(of, "verb", out);
    } else if changes {
        breach(of, "read", out);
    }
}

fn breach(item: &str, rule: &str, out: &mut Vec<Breach>) {
    out.push((item.to_owned(), rule.to_owned()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<String> {
        let list = breaches(text).unwrap();
        list.into_iter()
            .map(|(item, rule)| format!("{item} {rule}"))
            .collect()
    }

    #[test]
    fn a_consistent_api_passes() {
        let text = "impl Ctx {
            pub fn seed(&self, world: WorldHandle) -> Result<i64, Error> {}
            pub fn set_block(&mut self, world: WorldHandle, at: BlockPos) -> Result<(), Error> {}
            pub fn hide_npc(&mut self, viewer: PlayerHandle, uuid: Uuid) -> Result<(), Error> {}
            fn private(&mut self, at: [i32; 3]) {}
        }
        #[non_exhaustive]
        pub enum Cause { Fall }
        // closed: there are two hands.
        #[derive(Debug)]
        pub enum Hand { Main, Off }";
        assert!(found(text).is_empty(), "{:?}", found(text));
    }

    #[test]
    fn each_rule_finds_its_breach() {
        for (text, breach) in [
            (
                "impl Ctx { pub fn seed(&mut self) -> Result<i64, Error> {} }",
                "Ctx::seed read",
            ),
            (
                "impl Ctx { pub fn title(&mut self) -> Result<(), Error> {} }",
                "Ctx::title verb",
            ),
            (
                "impl Ctx { pub fn show_to_all(&mut self) {} }",
                "Ctx::show_to_all everyone",
            ),
            (
                "impl Ctx { pub fn show_a(&mut self, a: u8, viewer: P) {} }",
                "Ctx::show_a viewer",
            ),
            (
                "impl Ctx { pub fn show_a(&mut self, a: &Text) {} }",
                "Ctx::show_a text",
            ),
            (
                "impl View { pub fn at(p: [f64; 3]) {} }",
                "View::at position",
            ),
            (
                "mod a { pub struct Hit { pub uuid: String } }",
                "Hit::uuid uuid",
            ),
            ("pub struct Reply { pub ticket: Ticket }", "Reply ticket"),
            ("pub enum Cause { Fall }", "Cause closed"),
        ] {
            assert_eq!(found(text), [breach], "{text}");
        }
    }
}
