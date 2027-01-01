//! Done: answer the edge with the result.

use crate::model::{LoginDecision, StatusDecision, Text, Transition};

use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::state::{Core, Reply, Work};
use crate::kernel::events::wire::{Body, Datum};
use crate::kernel::tick::State;

pub(super) fn text(res: &Resolution, field: &str) -> Option<Text> {
    res.fields
        .iter()
        .find(|f| f.field == field)
        .and_then(|f| match f.values.first() {
            Some(Datum::Text(t)) => Some(t.clone()),
            _ => None,
        })
}

/// An accepted login, with the instance that a decision named, if one did.
fn allowed(work: &Work) -> LoginDecision {
    let named = work
        .resolution
        .fields
        .iter()
        .find(|f| f.field == "instance");
    match named.and_then(|f| f.values.first()) {
        Some(Datum::Str(name)) => LoginDecision::Route(name.clone()),
        _ => LoginDecision::Allow,
    }
}

/// The server list fields that decisions set.
fn status(res: &Resolution) -> StatusDecision {
    // A set that the decisions emptied has no field, only its winners.
    let mut d = StatusDecision {
        sample: res.winners.contains_key("sample").then(Vec::new),
        ..StatusDecision::default()
    };
    for f in &res.fields {
        let one = f.values.first();
        match (f.field.as_str(), one) {
            ("motd", Some(Datum::Text(t))) => d.motd = Some(t.clone()),
            ("version-name", Some(Datum::Str(s))) => d.version_name = Some(s.clone()),
            ("protocol", Some(Datum::Int(i))) => d.protocol = i32::try_from(*i).ok(),
            ("online", Some(Datum::Int(i))) => d.online = u32::try_from(*i).ok(),
            ("max", Some(Datum::Int(i))) => d.max = u32::try_from(*i).ok(),
            ("favicon", Some(Datum::Bytes(b))) => d.favicon = Some(b.clone()),
            ("sample", _) => {
                d.sample = Some(
                    f.values
                        .iter()
                        .filter_map(|v| match v {
                            Datum::Entry(e) => Some(e.clone()),
                            _ => None,
                        })
                        .collect(),
                );
            }
            _ => {}
        }
    }
    d
}

/// What the decisions of a switch make of the two vetoes.
fn transition(res: &Resolution) -> Transition {
    let cancelled = |field: &str| {
        let found = res.fields.iter().find(|f| f.field == field);
        found.is_some_and(|f| !f.values.is_empty())
    };
    match (cancelled("loading-screen"), cancelled("checks")) {
        (false, _) => Transition::Screen,
        (true, false) => Transition::Seamless,
        (true, true) => Transition::Unchecked,
    }
}

fn refusal(core: &Core, work: &Work) -> Option<Text> {
    if let Some(why) = &core.refused {
        let full = why.contains("full");
        return Some(Text::plain(if full {
            "The server is full".to_owned()
        } else {
            format!("Login refused: {why}")
        }));
    }
    if !work.resolution.cancelled {
        return None;
    }
    if let Some(t) = text(&work.resolution, "reason") {
        return Some(t);
    }
    Some(Text::plain(match work.closed_by.first() {
        Some((plugin, _)) => format!(
            "The login check of {plugin} timed out or failed, so logins are refused until an admin turns it off."
        ),
        None => "You are not allowed to join this server.".to_owned(),
    }))
}

impl State {
    pub(crate) fn finish(&mut self, mut core: Core, work: &Work) {
        let Some(reply) = core.reply.take() else {
            let dropped = work.resolution.cancelled || core.refused.is_some();
            match &core.body {
                Body::Console(c) => self.console_done(c.console, work.resolution.cancelled),
                Body::Client(e) if work.resolution.cancelled => self.cancel_client(e, work),
                Body::Change(c) if work.resolution.cancelled => self.cancel_change(c),
                Body::Damage(call) if dropped => self.drop_damage(call),
                Body::MobDeath(call) if dropped => self.cancel_mob_death(call, &work.resolution),
                Body::Life(call) if dropped => self.cancel_life(call, &work.resolution),
                Body::Act(call) if dropped => {
                    self.tell_refused_act(call, work);
                    self.cancel_act(call);
                }
                Body::Item(call) if dropped => self.cancel_item(call),
                Body::Build(call) if dropped => self.cancel_build(call),
                Body::EntityAct(call) if dropped => self.cancel_entity_act(call),
                Body::Client(e) if core.refused.is_none() => {
                    self.finish_chat(e, work);
                }
                _ => self.finish_join(&core, work),
            }
            return;
        };
        match reply {
            Reply::Ping(tx) => {
                // The edge may have stopped waiting; that is not an error.
                let decision = status(&work.resolution);
                self.tee(|| format!("status {decision:?}"));
                let _ = tx.send(decision);
            }
            Reply::Switch(tx) => {
                let transition = if core.refused.is_some() {
                    Transition::Screen
                } else {
                    transition(&work.resolution)
                };
                self.tee(|| format!("switch {transition:?}"));
                let _ = tx.send(transition);
            }
            Reply::Login(tx) => {
                let d = refusal(&core, work).map_or_else(|| allowed(work), LoginDecision::Refuse);
                self.tee(|| format!("login {d:?}"));
                // An accepted login that nobody waits for would keep its place.
                if let (Err(LoginDecision::Allow | LoginDecision::Route(_)), Body::Login(l)) =
                    (tx.send(d), &core.body)
                {
                    self.places.unanswered.push(l.profile.uuid);
                }
            }
        }
    }

    /// The tab list that the join event resolved, which tracking sends to the client.
    fn finish_join(&mut self, core: &Core, work: &Work) {
        let Body::Join(j) = &core.body else { return };
        let header = text(&work.resolution, "tab-header");
        let footer = text(&work.resolution, "tab-footer");
        if header.is_none() && footer.is_none() {
            return;
        }
        if let Some(&entity) = self.players.get(&j.profile.uuid) {
            let tab = &mut self.tracking.tab;
            tab.joined(
                entity,
                header.unwrap_or_default(),
                footer.unwrap_or_default(),
            );
        }
    }
}
