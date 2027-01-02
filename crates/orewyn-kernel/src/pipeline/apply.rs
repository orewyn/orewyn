//! Applying: re-check the result against live state, then change it.

use orewyn_contracts::EventDef;

use crate::kernel::events::chain::Applied;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::state::Core;
use crate::kernel::events::wire::{ApplyRequest, Body, Datum};
use crate::kernel::plugin::{Command, TickOutput};
use crate::kernel::plugin_progress::DONE;
use crate::kernel::slot::port::PluginCall;
use crate::kernel::tick::State;
use orewyn_contracts::logs;

impl State {
    pub(crate) fn apply_event(&mut self, def: &EventDef, core: &Core, res: &Resolution) -> Applied {
        if let Some(why) = self.stale_handle(res) {
            return Applied::Failed(why);
        }
        match &core.body {
            Body::Login(l) => {
                let max = usize::try_from(self.max_players()).unwrap_or(usize::MAX);
                if self.taken_places() >= max
                    && !self.commands.access.bypasses_player_limit(l.profile.uuid)
                {
                    return Applied::Refused("the server is full".to_owned());
                }
                self.places.hold(l.profile.uuid);
                self.expect_player(l.profile.uuid);
                Applied::Ok(Vec::new())
            }
            Body::Client(e) => match self.apply_action(e) {
                Ok(()) => Applied::Ok(Vec::new()),
                Err(why) => Applied::Refused(why),
            },
            Body::Block(change) => match self.apply_block_change(&core.world, change) {
                Ok(()) => Applied::Ok(Vec::new()),
                Err(why) => Applied::Refused(why),
            },
            Body::Portal(travel) => self.apply_portal(&core.world, travel, res),
            Body::Lightning(call) => self.apply_lightning(&core.world, call, res),
            Body::Rest(call) => self.apply_rest(&core.world, call),
            Body::Change(call) => self.apply_change_call(&core.world, call),
            Body::Life(call) => self.apply_life(call, res),
            Body::Damage(call) => self.apply_damage(call, res),
            Body::MobDeath(call) => self.apply_mob_death(call, res),
            Body::Effect(call) => self.apply_effect_change(&core.world, call, res),
            Body::Act(call) => self.apply_act(&core.world, call, res),
            Body::Item(call) => self.apply_item(&core.world, call),
            Body::Build(call) => self.apply_build(&core.world, call, res),
            Body::EntityAct(call) => self.apply_entity_act(&core.world, call, res),
            Body::Custom(payload) if def.id == DONE => self.apply_completed(payload),
            Body::Custom(payload) => self.apply_hook(def, core, payload, res),
            Body::Ping(_)
            | Body::Switch(_)
            | Body::Join(_)
            | Body::World(_)
            | Body::Console(_)
            | Body::Gateway(_) => Applied::Ok(Vec::new()),
        }
    }

    /// A handle in the result that no longer points at a live player.
    /// Names the check `handle`, so the decision that carried it drops.
    fn stale_handle(&self, res: &Resolution) -> Option<String> {
        res.fields
            .iter()
            .flat_map(|f| &f.values)
            .any(|v| matches!(v, Datum::Player(h) if self.handles.resolve(*h).is_none()))
            .then(|| "handle".to_owned())
    }

    /// Calls the apply hook of the plugin that defines the event.
    fn apply_hook(
        &mut self,
        def: &EventDef,
        core: &Core,
        payload: &[u8],
        res: &Resolution,
    ) -> Applied {
        let Some(definer) = self.catalog.definer(&def.id).cloned() else {
            return Applied::Ok(Vec::new());
        };
        let found = self.routes.slot(definer.as_str());
        let Some(i) = found.filter(|&i| self.slots.get(i).is_some_and(|s| !s.pause.is_paused()))
        else {
            return Applied::Refused(format!(
                "{definer}, which defines the event, is not running"
            ));
        };
        let request = ApplyRequest {
            event: def.id.clone(),
            id: core.id,
            world: core.world.to_string(),
            payload: payload.to_vec(),
            fields: res.fields.clone(),
        };
        match self.call_with(i, PluginCall::Tick, |input| input.apply = Some(request)) {
            Err(e) => {
                let raised = self.accept(i, TickOutput::default());
                self.defer_raised(raised);
                Applied::Refused(format!("the apply hook of {definer} failed: {e}"))
            }
            Ok(out) => {
                if let Some(check) = out.verdict.as_ref().and_then(|v| v.failed_check.clone()) {
                    for c in &out.commands {
                        if let Command::Log { level, message } = c {
                            logs::line(&definer, *level, message);
                        }
                    }
                    let raised = self.accept(i, TickOutput::default());
                    self.defer_raised(raised);
                    return Applied::Failed(check);
                }
                Applied::Ok(self.accept(i, out))
            }
        }
    }
}
