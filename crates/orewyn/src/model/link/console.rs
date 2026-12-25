//! Commands and what the cluster says, which reach the kernel from outside its players.

use tokio::sync::oneshot;

use super::{EdgeEvent, EdgeLink};
use crate::model::ClusterSaid;
use crate::model::command::Suggestions;
use crate::model::management::{ManagementCall, ManagementReply};

impl EdgeLink {
    /// Gives the kernel a command line of standard input.
    pub fn console(&self, line: String) {
        self.presence_event(EdgeEvent::Console { line, answer: None });
    }

    /// Gives the kernel a command line of RCON, which waits for the answer. The
    /// receiver ends with an error when the kernel did not take the line.
    #[must_use]
    pub fn rcon(&self, line: String) -> oneshot::Receiver<String> {
        let (answer, said) = oneshot::channel();
        self.presence_event(EdgeEvent::Console {
            line,
            answer: Some(answer),
        });
        said
    }

    /// Gives the kernel what came from the cluster.
    pub fn cluster(&self, said: ClusterSaid) {
        self.presence_event(EdgeEvent::Cluster(said));
    }

    /// Gives the kernel a call of the management protocol. The receiver ends
    /// with an error when the kernel did not take it.
    #[must_use]
    pub fn manage(&self, call: ManagementCall) -> oneshot::Receiver<ManagementReply> {
        let (answer, reply) = oneshot::channel();
        self.presence_event(EdgeEvent::Manage { call, answer });
        reply
    }

    /// Asks what may complete the last word of `line`, at the level of the
    /// console. The receiver ends with an error when the kernel did not take
    /// the question.
    #[must_use]
    pub fn console_complete(&self, line: String) -> oneshot::Receiver<Suggestions> {
        let (answer, found) = oneshot::channel();
        // A full queue drops the question: the typist asks again.
        let _ = self.presence.try_send(EdgeEvent::Complete { line, answer });
        found
    }
}
