//! The answers of the host services, on their way to the copy that asked.

use crate::kernel::plugin::BusMessage;
use crate::kernel::tick::State;
use crate::kernel::worlds::Job;
use crate::model::{HostReply, Input};

impl State {
    /// Records the answer of a job, frees its place and delivers it.
    pub(crate) fn job_reply(
        &mut self,
        input: fn(Box<HostReply>) -> Input,
        job: Job,
        sender: &str,
        reply: Box<HostReply>,
    ) {
        self.note(|| input(reply.clone()));
        self.worlds.end_job(&reply.plugin, job);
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
            tracing::warn!(
                plugin.id = %reply.plugin,
                "a reply of {sender} was dropped: the copy that asked is gone"
            );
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
