//! The line editor on a terminal.
//!
//! `ponytail:` the history lasts as long as the instance. Upgrade path: a
//! history file that only the instance's user can read, without the lines that
//! name addresses.

use std::io::{IsTerminal as _, stdin, stdout};
use std::time::Duration;

use orewyn::instance::Completer;
use rustyline::completion::{Completer as Completes, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{CompletionType, Config, Context, Editor, Helper};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use super::output::Printing;
use super::terminal::Terminal;
use super::{Typed, send};

const PROMPT: &str = "> ";
/// Time for the kernel to answer a Tab.
const COMPLETE_TIMEOUT: Duration = Duration::from_secs(2);

/// What the editor holds until the console closes.
pub(super) struct Running {
    // Declared first, so dropped first: the log is written out while the
    // editor still draws, and then the terminal is given back.
    _printing: Printing,
    _terminal: Terminal,
}

struct Commands {
    completer: Completer,
    runtime: Handle,
}

impl Completes for Commands {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let typed = line.get(..pos).unwrap_or(line);
        let found = self.completer.complete(typed);
        let found = self
            .runtime
            .block_on(async { tokio::time::timeout(COMPLETE_TIMEOUT, found).await });
        let Ok(Ok(found)) = found else {
            return Ok((pos, Vec::new()));
        };
        // The answer counts characters and the editor counts bytes.
        let start = typed
            .char_indices()
            .nth(found.start)
            .map_or(typed.len(), |(at, _)| at);
        let pairs = found.items.into_iter().map(|word| Pair {
            display: word.clone(),
            replacement: word,
        });
        Ok((start, pairs.collect()))
    }
}

impl Hinter for Commands {
    type Hint = String;
}
impl Highlighter for Commands {}
impl Validator for Commands {}
impl Helper for Commands {}

/// Starts the editor, or `None` when standard input and output are not a
/// terminal that it can draw on.
pub(super) fn start(completer: Completer, to: mpsc::Sender<Typed>) -> Option<Running> {
    if !(stdin().is_terminal() && stdout().is_terminal()) {
        return None;
    }
    let terminal = Terminal::save()?;
    let config = Config::builder()
        .completion_type(CompletionType::List)
        .auto_add_history(true)
        // A pasted block runs line by line, as piped input does.
        .bracketed_paste(false)
        .build();
    let mut editor = Editor::<Commands, DefaultHistory>::with_config(config).ok()?;
    editor.set_helper(Some(Commands {
        completer,
        runtime: Handle::current(),
    }));
    // Fails on a terminal that cannot be drawn on, such as `TERM=dumb`.
    let printer = editor.create_external_printer().ok()?;
    let printing = Printing::start(printer);
    std::thread::spawn(move || {
        loop {
            match editor.readline(PROMPT) {
                Ok(line) if send(&to, &line) => {}
                Err(ReadlineError::Interrupted) => {
                    // The instance may be stopping already.
                    let _ = to.blocking_send(Typed::Stop);
                    break;
                }
                // Ctrl-D ends the console and the instance runs on.
                Ok(_) | Err(_) => break,
            }
        }
    });
    Some(Running {
        _printing: printing,
        _terminal: terminal,
    })
}
