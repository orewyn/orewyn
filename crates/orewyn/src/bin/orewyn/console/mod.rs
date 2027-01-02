//! The console of the instance: command lines typed on standard input, each at
//! operator level 4 ([ADR-0247](../../../../docs/adr/ADR-0247-the-console-is-a-line-editor.md)).
//! On a terminal it is a line editor with history and Tab completion, and the
//! log prints above the prompt. A pipe or a file is read line by line.

mod editor;
mod output;
mod terminal;

use orewyn::instance::Completer;
use tokio::sync::mpsc;

pub(crate) use output::Output;

/// What the person at the console did.
#[derive(Debug)]
pub(crate) enum Typed {
    /// A command line, never empty.
    Line(String),
    /// Ctrl-C at the prompt, where the terminal sends no signal.
    Stop,
}

/// The running console. Dropping it gives the terminal back.
pub(crate) struct Console {
    typed: mpsc::Receiver<Typed>,
    editor: Option<editor::Running>,
}

impl Console {
    /// The next thing typed; `None` once the input has ended.
    pub(crate) async fn typed(&mut self) -> Option<Typed> {
        self.typed.recv().await
    }

    /// Writes what the log still holds and leaves the terminal as it was.
    pub(crate) fn close(&mut self) {
        orewyn::instance::logging::flush();
        drop(self.editor.take());
    }
}

/// Starts reading. A thread reads, so that shutdown never waits for a line.
pub(crate) fn start(completer: Completer) -> Console {
    let (tx, typed) = mpsc::channel(16);
    let editor = editor::start(completer, tx.clone());
    if editor.is_none() {
        std::thread::spawn(move || plain(&tx));
    }
    Console { typed, editor }
}

/// Sends a line on; `false` when nothing takes lines any more.
fn send(to: &mpsc::Sender<Typed>, line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || to.blocking_send(Typed::Line(line.to_owned())).is_ok()
}

/// Reads a standard input that is not a terminal.
fn plain(to: &mpsc::Sender<Typed>) {
    for line in std::io::stdin().lines() {
        if !line.is_ok_and(|line| send(to, &line)) {
            break;
        }
    }
}
