//! One plugin in the kernel's schedule.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orewyn_contracts::{DecisionKind, EventDef, Manifest, PluginId};

use crate::kernel::events::state::Core;
use crate::kernel::events::wire::Body;
use crate::kernel::plugin::PluginInstance;
use crate::kernel::tick::beside::Beside;
use crate::kernel::trap_pause::Pause;

pub(crate) mod deliver;
pub(crate) mod lane;
pub(crate) mod port;
pub(crate) mod seat;
mod send;

/// A plugin that the kernel calls each tick.
pub struct PluginSlot {
    /// The checked manifest.
    pub manifest: Arc<Manifest>,
    /// The running plugin, native or WebAssembly, and what it has been sent.
    pub(crate) seat: Arc<seat::Seat>,
    /// The inbox, which the plugins that it can reach share.
    pub(crate) lane: Arc<lane::Lane>,
    /// The threads that run it; `None` until the kernel has them, and then calls run inline.
    pub(crate) threads: Option<Arc<Beside>>,
    /// Its own limit for a call in step, if it has one.
    pub(crate) deadline: Option<Duration>,
    /// Whether it has a tick system. Kept here, so that no reload waits to ask.
    pub(crate) ticks: bool,
    /// The last tick that a tick event of this plugin covers; `None` before the first tick.
    heard: Option<u64>,
    /// Whether the plugin was called since the systems of the last tick.
    pub(crate) called: bool,
    /// Traps so far.
    pub(crate) traps: u32,
    /// What its traps led to: a pause, and what waits for its end.
    pub(crate) pause: Pause,
}

impl PluginSlot {
    /// A slot for a plugin that starts on.
    #[must_use]
    pub fn new(manifest: impl Into<Arc<Manifest>>, instance: Box<dyn PluginInstance>) -> Self {
        let deadline = instance.deadline();
        let ticks = instance.ticks();
        Self {
            manifest: manifest.into(),
            seat: Arc::new(seat::Seat::new(instance)),
            lane: Arc::default(),
            threads: None,
            deadline,
            ticks,
            heard: None,
            called: false,
            traps: 0,
            pause: Pause::default(),
        }
    }

    /// The tick event that the inbox holds in `tick`: the ticks that it stands for, when the
    /// plugin takes it `now`. While it cannot, later ticks add themselves to the event
    /// ([ADR-1990](../../../docs/adr/ADR-1990-the-tick-is-an-event.md)).
    pub(crate) fn take_tick(&mut self, tick: u64, now: bool) -> Option<u32> {
        let heard = *self.heard.get_or_insert_with(|| tick.saturating_sub(1));
        now.then(|| {
            self.heard = Some(tick);
            u32::try_from(tick.saturating_sub(heard)).unwrap_or(u32::MAX)
        })
    }

    /// Whether the plugin hears the tick in `tick`: it hears each one, a player is
    /// `online`, or it is called for something else anyway. A tick that it sleeps through
    /// is not counted in its next one.
    pub(crate) fn wakes(&mut self, tick: u64, online: bool) -> bool {
        let sub = self.manifest.events.get(crate::kernel::tick::TICK);
        let wakes = online || self.called || sub.is_none_or(|sub| sub.when.is_none());
        if !wakes {
            self.heard = Some(tick);
        }
        wakes
    }

    /// The plugin ID.
    #[must_use]
    pub fn id(&self) -> &PluginId {
        &self.manifest.id
    }

    /// The kinds that the plugin declared, for each field of an event.
    /// Whether chat lines wait while this plugin does not answer.
    pub(crate) fn holds_chat(&self) -> bool {
        let chat = self.manifest.events.get("orewyn:player/chat");
        chat.is_some_and(|sub| sub.hold)
    }

    pub(crate) fn declared_kinds(&self, def: &EventDef) -> BTreeMap<String, Vec<DecisionKind>> {
        self.manifest
            .events
            .get(&def.id)
            .map(|e| e.declared(def))
            .unwrap_or_default()
    }

    /// Whether the `items` and `blocks` of the plugin's subscription let it hear an event
    /// about this body. An event that is about no use of an item passes.
    pub(crate) fn hears(&self, event: &str, body: &Body) -> bool {
        body.item_use()
            .is_none_or(|(item, block)| self.hears_use(event, item, block))
    }

    /// The places of the events that the plugin hears, among those of one type.
    pub(crate) fn heard(&self, event: &str, items: &[&Core]) -> Vec<usize> {
        let all = items.iter().enumerate();
        let heard = all.filter(|(_, core)| self.hears(event, &core.body));
        heard.map(|(at, _)| at).collect()
    }

    pub(crate) fn hears_use(&self, event: &str, item: &str, block: &str) -> bool {
        let sub = self.manifest.events.get(event);
        sub.is_none_or(|sub| sub.hears_use(item, block))
    }

    /// Whether the plugin gets this event to decide: the event has fields and
    /// the plugin declared decisions, or subscribed without asking to react.
    pub(crate) fn decides(&self, def: &EventDef) -> bool {
        let Some(sub) = self.manifest.events.get(&def.id) else {
            return false;
        };
        if def.fields.is_empty() {
            return false;
        }
        !sub.sets.is_empty() || !sub.decide.is_empty() || !sub.react
    }

    /// Whether the plugin sees the result of this event: it asked to react,
    /// or the event has no field to decide.
    pub(crate) fn reacts(&self, def: &EventDef) -> bool {
        self.manifest
            .events
            .get(&def.id)
            .is_some_and(|sub| sub.react || def.fields.is_empty())
    }
}
