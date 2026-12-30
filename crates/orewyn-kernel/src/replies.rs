//! The answers of the host services, on their way to the plugin that asked.

use crate::kernel::plugin::HostMessage;
use crate::kernel::tick::State;
use crate::kernel::worlds::Job;
use crate::model::{HostReply, Input};

/// The sender of the answers of `fetch-biomes` of `host:blocks`.
pub(crate) const BIOMES_SENDER: &str = "host:blocks/biomes";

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

    /// Puts the answer of a host service into the inbox of the plugin that asked,
    /// as a message from `sender`.
    pub(crate) fn host_reply(&mut self, sender: &str, reply: HostReply) {
        let live = self.slots.iter().any(|s| s.id().as_str() == reply.plugin);
        if !live {
            tracing::warn!(
                plugin.id = %reply.plugin,
                "a reply of {sender} was dropped: the plugin that asked is gone"
            );
            return;
        }
        self.inboxes
            .entry(reply.plugin)
            .or_default()
            .push(HostMessage {
                from: sender.to_owned(),
                seq: reply.ticket,
                payload: reply.bytes,
            });
    }
}
