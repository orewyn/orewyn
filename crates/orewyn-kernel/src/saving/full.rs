//! Saving everything: at once, for a stop, or beside the ticks, for a save that is asked for
//! and for a backup
//! ([ADR-3943](../../../../docs/adr/ADR-3943-backups-and-full-saves-write-beside-the-ticks.md)).

use tokio::sync::oneshot;

use crate::model::{ManagementReply, Notice};

use crate::kernel::chunks::Mark;
use crate::kernel::commands::Source;
use crate::kernel::tick::State;

/// Who asked for a full save, and hears how it ended.
pub(crate) enum Asker {
    /// `save-all`, with the RCON client that waits for it.
    Command {
        by: Box<Source>,
        reply: Option<oneshot::Sender<String>>,
    },
    /// A client of the management protocol.
    Management(oneshot::Sender<ManagementReply>),
    /// Plugins, each with its ticket.
    Plugins(Vec<(String, u64)>),
    /// A replay, where nobody waits.
    Nobody,
}

/// A save whose chunks the writers hold.
pub(crate) struct Writing {
    chunks: Vec<(String, Mark)>,
    /// What else was not saved.
    failed: Vec<String>,
}

/// The full saves that are asked for and under way.
#[derive(Default)]
pub(crate) struct FullSaves {
    asked: Vec<Asker>,
    writing: Option<(Writing, Vec<Asker>)>,
}

impl State {
    /// Saves what a stop saves, between a `saving` and a `saved` notification,
    /// and returns what was not written besides chunks and players.
    pub(crate) fn save_all(&mut self) -> Vec<String> {
        let _save = tracing::info_span!(parent: None, "minecraft.save").entered();
        self.finish_backup();
        self.notify(Notice::Saving);
        self.save_players();
        self.flush_player_files();
        self.flush_chunks();
        let failed = self.save_besides_chunks();
        self.watch_saves();
        self.notify(Notice::Saved);
        failed
    }

    /// A save on request that cannot answer later; false if something was not saved.
    pub(crate) fn save_now(&mut self) -> bool {
        let failed = self.save_all();
        self.unsaved(failed).is_empty()
    }

    fn save_besides_chunks(&mut self) -> Vec<String> {
        let mut failed = self.save_clocks();
        failed.extend(self.save_borders());
        failed.extend(self.save_weather());
        failed.extend(self.save_tickets());
        failed.extend(self.save_values());
        failed.extend(self.save_maps());
        failed.extend(self.save_command_storage());
        failed.extend(self.save_scoreboard());
        failed.extend(self.checkpoint_pregeneration());
        failed
    }

    /// [`Self::save_all`] that hands the chunks to the writers and waits for none of them.
    pub(crate) fn snapshot_all(&mut self) -> Writing {
        let _save = tracing::info_span!(parent: None, "minecraft.save").entered();
        self.notify(Notice::Saving);
        self.save_players();
        self.flush_player_files();
        let ids: Vec<String> = self.chunks.keys().cloned().collect();
        for id in &ids {
            self.finish_loads(id);
            self.settle_entities(id);
        }
        let pool = &self.pool;
        let worlds = self.chunks.iter_mut();
        let chunks = worlds
            .map(|(id, c)| (id.clone(), c.snapshot_save(pool)))
            .collect();
        let failed = self.save_besides_chunks();
        Writing {
            chunks,
            failed: self.unsaved_besides_chunks(failed),
        }
    }

    pub(crate) fn has_written(&self, writing: &Writing) -> bool {
        writing.chunks.iter().all(|(id, mark)| {
            let chunks = self.chunks.get(id);
            chunks.is_none_or(|c| c.has_written(mark))
        })
    }

    /// Ends a snapshot that is written, and returns what of it was not saved.
    pub(crate) fn end_snapshot(&mut self, writing: Writing) -> Vec<String> {
        self.watch_saves();
        self.notify(Notice::Saved);
        let mut unsaved = Vec::new();
        for (world, mark) in &writing.chunks {
            let missing = self.chunks.get(world).map_or(0, |c| c.missing(mark));
            if missing > 0 {
                unsaved.push(format!("{missing} chunks of world {world}"));
            }
        }
        unsaved.extend(writing.failed);
        unsaved
    }

    /// Saves everything, and tells `asker` when it is written.
    pub(crate) fn ask_save(&mut self, asker: Asker) {
        self.health.saves.asked.push(asker);
    }

    /// Starts the save that is asked for, and answers the one that is written. While a
    /// backup holds the chunks back, a save waits for its end.
    pub(crate) fn tick_full_saves(&mut self) {
        let saves = &self.health.saves;
        let free = saves.writing.is_none() && !self.health.backups.copying();
        if free && !saves.asked.is_empty() {
            let askers = std::mem::take(&mut self.health.saves.asked);
            self.health.saves.writing = Some((self.snapshot_all(), askers));
        }
        let writing = self.health.saves.writing.as_ref();
        if writing.is_some_and(|(w, _)| self.has_written(w))
            && let Some((writing, askers)) = self.health.saves.writing.take()
        {
            let complete = self.end_snapshot(writing).is_empty();
            self.answer_saves(askers, complete);
        }
    }

    /// Answers every save that still waits, after the save of a stop.
    pub(crate) fn answer_saves_at_stop(&mut self, complete: bool) {
        let saves = std::mem::take(&mut self.health.saves);
        let writing = saves.writing.into_iter().flat_map(|(_, askers)| askers);
        let askers = writing.chain(saves.asked).collect();
        self.answer_saves(askers, complete);
    }

    fn answer_saves(&mut self, askers: Vec<Asker>, complete: bool) {
        for asker in askers {
            match asker {
                Asker::Command { by, reply } => self.save_answered(&by, reply, complete),
                Asker::Management(answer) => {
                    // The client that asked may have gone.
                    let _ = answer.send(ManagementReply::Done(complete));
                }
                Asker::Plugins(saves) => self.tell_saved(saves, complete),
                Asker::Nobody => {}
            }
        }
    }
}
