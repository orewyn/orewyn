//! The thread that copies a backup, and waits until it may read the chunks.

use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use crate::model::backup::Copying;

/// The thread that copies.
#[derive(Debug)]
struct Thread {
    /// Dropped without a word, it ends the copy.
    go: Option<Sender<()>>,
    copy: JoinHandle<Result<String, String>>,
}

impl Copying for Thread {
    fn release(&mut self) {
        if let Some(go) = self.go.take() {
            // A thread that has failed already says so when it is waited for.
            let _ = go.send(());
        }
    }

    fn is_done(&self) -> bool {
        self.copy.is_finished()
    }

    fn wait(mut self: Box<Self>) -> Result<String, String> {
        self.go = None;
        self.copy
            .join()
            .unwrap_or_else(|_| Err("the copy stopped".to_owned()))
    }
}

/// Runs `copy` on a thread of its own, with what it waits on before it reads the chunks.
pub(super) fn spawn(
    copy: impl FnOnce(Box<dyn FnOnce() -> std::io::Result<()>>) -> Result<String, String>
    + Send
    + 'static,
) -> Result<Box<dyn Copying>, String> {
    let (go, released) = channel::<()>();
    let ready = move || {
        let unsaved = |_| std::io::Error::other("not everything was saved");
        released.recv().map_err(unsaved)
    };
    let copy = std::thread::Builder::new()
        .name("backup".to_owned())
        .spawn(move || copy(Box::new(ready)))
        .map_err(|e| e.to_string())?;
    Ok(Box::new(Thread { go: Some(go), copy }))
}
