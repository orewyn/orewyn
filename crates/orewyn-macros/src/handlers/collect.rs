//! Walks the methods of a handlers block: which are handlers, which are
//! commands, and what is wrong with them.

use syn::{Attribute, Error, FnArg, ImplItem, ImplItemFn, ItemImpl, LitStr, Result, Type};

use super::command::{self, CommandMethod};
use super::dispatch::{Marked, Role};
use super::suggests::{self, Suggests};
use super::{BLOCKS, PLAIN, moderate};
use crate::manifest::{self, Manifest};

/// The events that `#[orewyn::interact]` is made of.
const INTERACT_EVENTS: [&str; 5] = [
    "orewyn:player/swing",
    "orewyn:player/dig",
    "orewyn:player/use-on-block",
    "orewyn:player/use-item",
    "orewyn:player/step-on-block",
];

/// What the block holds.
pub(super) struct Found {
    pub(super) marked: Vec<Marked>,
    pub(super) commands: Vec<CommandMethod>,
    /// Every error of the block, to report them together.
    pub(super) errors: Option<Error>,
}

impl Found {
    fn fail(&mut self, e: Error) {
        match &mut self.errors {
            Some(all) => all.combine(e),
            none => *none = Some(e),
        }
    }
}

/// Whether the attribute is `#[orewyn::name]`.
fn is_orewyn(attr: &Attribute, name: &str) -> bool {
    let segments = &attr.path().segments;
    segments.len() == 2 && segments[0].ident == "orewyn" && segments[1].ident == name
}

fn role(attr: &Attribute) -> Result<Option<Role>> {
    let Some(ident) = attr.path().segments.last().map(|s| s.ident.to_string()) else {
        return Ok(None);
    };
    let is_orewyn = attr.path().segments.len() == 2 && attr.path().segments[0].ident == "orewyn";
    if !is_orewyn {
        return Ok(None);
    }
    Ok(match ident.as_str() {
        "on" => Some(Role::Decide(attr.parse_args()?)),
        "react" => Some(Role::React(attr.parse_args()?)),
        "on_world" => Some(Role::World(attr.parse_args()?)),
        "interact" => Some(Role::Interact),
        "moderate" => Some(Role::Moderate),
        other => {
            let mut plain = PLAIN.iter().chain(&BLOCKS);
            plain.find(|p| **p == other).map(|p| Role::Plain(p))
        }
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
            "the handler is for `{}`, but orewyn.toml does not subscribe plugin `{}` to it; add [plugin.events.\"{}\"]",
            event.value(),
            manifest::id_of(plugin),
            event.value()
        ),
    ))
}

/// Takes the `orewyn` attributes off the methods and reads them.
pub(super) fn methods(imp: &mut ItemImpl, manifest: &Manifest, id: Option<&str>) -> Result<Found> {
    let mut found = Found {
        marked: Vec::new(),
        commands: Vec::new(),
        errors: None,
    };
    let mut suggests = Vec::new();
    for it in &mut imp.items {
        let ImplItem::Fn(f) = it else { continue };
        commands_of(f, &mut found, &mut suggests);
        let Some(role) = role_of(f)? else { continue };
        let event = match &role {
            Role::Decide(e) | Role::React(e) | Role::World(e) => {
                if let Err(e) = check_subscribed(manifest, id, e) {
                    found.fail(e);
                }
                match event_type(f) {
                    Ok(t) => Some(t),
                    Err(e) => {
                        found.fail(e);
                        continue;
                    }
                }
            }
            Role::Plain(_) => None,
            Role::Interact => {
                for name in INTERACT_EVENTS {
                    let event = LitStr::new(name, f.sig.ident.span());
                    if let Err(e) = check_subscribed(manifest, id, &event) {
                        found.fail(e);
                    }
                }
                None
            }
            Role::Moderate => None,
        };
        found.marked.push(Marked {
            name: f.sig.ident.clone(),
            role,
            event,
        });
    }
    if let Err(e) = one_handler_per_click(&found.marked) {
        found.fail(e);
    }
    if let Err(e) = one_moderator(&found.marked) {
        found.fail(e);
    }
    if let Err(e) = suggests::attach(&mut found.commands, suggests) {
        found.fail(e);
    }
    if let Err(e) = command::no_duplicates(&found.commands) {
        found.fail(e);
    }
    Ok(found)
}

/// An `on` handler would take its event from `interact` without a word.
fn one_handler_per_click(marked: &[Marked]) -> Result<()> {
    if !marked.iter().any(|m| matches!(m.role, Role::Interact)) {
        return Ok(());
    }
    let taken = marked.iter().find_map(|m| match &m.role {
        Role::Decide(e) if INTERACT_EVENTS.contains(&e.value().as_str()) => Some(e),
        _ => None,
    });
    match taken {
        Some(e) => Err(Error::new(
            e.span(),
            "`#[orewyn::interact]` already handles this event; use one of the two",
        )),
        None => Ok(()),
    }
}

/// `moderate` is the one handler of each event with typed text.
fn one_moderator(marked: &[Marked]) -> Result<()> {
    let mut moderators = marked.iter().filter(|m| matches!(m.role, Role::Moderate));
    if moderators.next().is_none() {
        return Ok(());
    }
    if let Some(second) = moderators.next() {
        return Err(Error::new(
            second.name.span(),
            "a plugin has one `#[orewyn::moderate]` method",
        ));
    }
    marked.iter().try_for_each(|m| match &m.role {
        Role::Decide(e) => moderate::taken(e),
        _ => Ok(()),
    })
}

/// Reads the `#[orewyn::command]` and `#[orewyn::suggests]` attributes of a method.
fn commands_of(f: &mut ImplItemFn, found: &mut Found, suggests: &mut Vec<Suggests>) {
    let (mine, attrs): (Vec<_>, Vec<_>) = std::mem::take(&mut f.attrs)
        .into_iter()
        .partition(|a| is_orewyn(a, "command"));
    let (asking, attrs): (Vec<_>, Vec<_>) =
        attrs.into_iter().partition(|a| is_orewyn(a, "suggests"));
    f.attrs = attrs;
    for a in &asking {
        match suggests::read(a, f) {
            Ok(s) => suggests.push(s),
            Err(e) => found.fail(e),
        }
    }
    for a in &mine {
        match command::read(a, f) {
            Ok(c) => found.commands.push(c),
            Err(e) => found.fail(e),
        }
    }
}

/// The one handler attribute of a method, if it has one.
fn role_of(f: &mut ImplItemFn) -> Result<Option<Role>> {
    let mut found = None;
    let mut keep = Vec::new();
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
    Ok(found)
}
