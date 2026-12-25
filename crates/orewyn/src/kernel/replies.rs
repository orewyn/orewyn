//! The answers of the host services that do not answer in the call.

use crate::kernel::tick::State;
use crate::kernel::{
    BusMessage, DATABASE_SENDER, IMAGES_SENDER, JOBS_SENDER, Job, PROFILES_SENDER,
    STRUCTURES_SENDER,
};
use crate::model::{EdgeEvent, HostReply, Input};

impl State {
    /// Records the answer of a host service, frees the place of its job and gives it to the
    /// copy that asked. Any other event is ignored.
    pub(crate) fn service_reply(&mut self, event: EdgeEvent) {
        let (reply, input, job, sender): (_, fn(Box<HostReply>) -> Input, _, _) = match event {
            EdgeEvent::Database(r) => (r, Input::Database, None, DATABASE_SENDER),
            EdgeEvent::Located(r) => (r, Input::Located, Some(Job::Search), STRUCTURES_SENDER),
            EdgeEvent::Rendered(r) => (r, Input::Rendered, Some(Job::Render), IMAGES_SENDER),
            EdgeEvent::Computed(r) => (r, Input::Computed, Some(Job::Compute), JOBS_SENDER),
            EdgeEvent::Profiled(r) => (r, Input::Profiled, Some(Job::Profile), PROFILES_SENDER),
            _ => return,
        };
        self.note(|| input(reply.clone()));
        if let Some(job) = job {
            self.worlds.end_job(&reply.plugin, job);
        }
        self.host_reply(sender, *reply);
    }

    /// Puts the answer of a host service into the inbox of the copy that asked,
    /// as a message from `sender`.
    pub(crate) fn host_reply(&mut self, sender: &str, reply: HostReply) {
        let region = self.absorbed_into(&reply.world, reply.region);
        let live = self.slots.iter().any(|s| {
            s.on && s.id().as_str() == reply.plugin
                && s.world.as_deref().unwrap_or_default() == reply.world
                && s.region.map_or(0, |r| r.0) == region
        });
        if !live {
            tracing::warn!(plugin = %reply.plugin, "a reply of {sender} was dropped: the copy that asked is gone");
            return;
        }
        self.inboxes
            .entry((reply.plugin, reply.world, region))
            .or_default()
            .push(BusMessage {
                from: sender.to_owned(),
                from_region: None,
                seq: reply.ticket,
                payload: reply.bytes,
            });
    }
}
