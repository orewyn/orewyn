//! `level.hold-reactions` and `level.next-reaction`: the hooks of the plugin's own blocks, run
//! by the plugin inside its change, in vanilla's order
//! ([ADR-3572](../../../../docs/adr/ADR-3572-a-plugin-runs-its-own-hooks-inside-a-set.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::packed;

use super::level::Level;
use crate::kernel::blocks::paused::Frame;
use crate::kernel::blocks::write::Editor;
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;

/// The most changes that can stop inside one another, as deep as a plugin's hooks go.
const MAX_FRAMES: usize = 512;

/// A hook of the plugin's own block that stops a change: the hook, the block and its word.
pub type Reaction = (BlockHook, u64, u64);

impl Level {
    /// Makes the next change stop at the hooks of the plugin's own blocks.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or 512 changes inside one another.
    pub fn hold_reactions(&mut self, world: Handle) -> Result<(), String> {
        self.check(world)?;
        if self.frames.len() >= MAX_FRAMES {
            return Err(format!("at most {MAX_FRAMES} changes inside one another"));
        }
        self.frames.push(Frame::new(self.owner));
        self.hold = true;
        Ok(())
    }

    /// Goes on with the newest stopped change until its next hook, and gives the sections
    /// whose copies are stale because of it. With no hook left the change is over.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn next_reaction(&mut self, world: Handle) -> Result<(Vec<u64>, Option<Reaction>), String> {
        self.check(world)?;
        if self.frames.is_empty() {
            return Ok((Vec::new(), None));
        }
        self.hold = true;
        let mut next = None;
        let outdated = self.journaled(None, |editor| {
            next = editor.proceed();
            if next.is_none() {
                editor.paused = None;
            }
            Ok(())
        })?;
        let reaction = next.map(|s| (s.hook, s.at, s.data.unwrap_or_default()));
        Ok((outdated, reaction))
    }

    /// Ends the changes that the plugin left stopped. Their hooks wait for the next call.
    pub(super) fn release(&mut self) {
        while let Some(frame) = self.frames.last_mut() {
            frame.owner = 0;
            self.hold = true;
            let mut left = Vec::new();
            let ran = self.journaled(None, |editor| {
                while let Some(start) = editor.proceed() {
                    left.push(start);
                }
                editor.paused = None;
                Ok(())
            });
            self.chunks.ticks.claimed.starts.append(&mut left);
            if ran.is_err() {
                break;
            }
        }
    }

    /// Runs what can change blocks, and gives the sections whose copies are stale because of it.
    /// The plugin applies `own` to its copy itself.
    pub(super) fn journaled(
        &mut self,
        mut own: Option<(Pos, u32)>,
        run: impl FnOnce(&mut Editor<'_>) -> Result<(), String>,
    ) -> Result<Vec<u64>, String> {
        self.chunks.journal = Some(Vec::new());
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        editor.swap_queue(&mut self.queue);
        if std::mem::take(&mut self.hold) {
            editor.paused = self.frames.pop();
        }
        let done = run(&mut editor);
        editor.swap_queue(&mut self.queue);
        self.frames.extend(editor.paused.take());
        let journal = self.chunks.journal.take().unwrap_or_default();
        done?;
        let outdated: BTreeSet<u64> = journal
            .into_iter()
            .filter(|&change| own.take_if(|o| *o == change).is_none())
            .map(|(p, _)| packed::section_of(p.into()))
            .filter(|s| self.held.sections.contains_key(s))
            .collect();
        Ok(outdated.into_iter().collect())
    }
}
