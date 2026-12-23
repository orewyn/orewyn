//! Command lines that reach the kernel from outside the game.

use tokio::sync::oneshot;

use super::{EdgeEvent, EdgeLink};
use crate::command::Suggestions;

impl EdgeLink {
    /// Gives the kernel a command line of standard input.
    pub fn console(&self, line: String) {
        self.presence_event(EdgeEvent::Console { line, answer: None });
    }

    /// Like [`EdgeLink::console`], for a console that shows the answer. The
    /// receiver ends with an error when the kernel did not take the line.
    #[must_use]
    pub fn console_asked(&self, line: String) -> oneshot::Receiver<String> {
        let (answer, said) = oneshot::channel();
        self.presence_event(EdgeEvent::Console {
            line,
            answer: Some(answer),
        });
        said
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
