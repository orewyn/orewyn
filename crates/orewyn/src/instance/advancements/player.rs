//! One player's advancements, as the kernel drives them.

use crate::clock::Clock;
use std::sync::{Arc, PoisonError};
use std::time::SystemTime;

use uuid::Uuid;

use super::{Shared, facts, screen};
use crate::model::{
    AdvancementFrame, AdvancementReads, AdvancementScreen, AdvancementState, Announcement, Deed,
    Doer, Earned, PlayerAdvancements,
};
use crate::vanilla::progress::catalogue::{AdvIdx, CritIdx, Frame};
use crate::vanilla::progress::predicate::NoExternal;
use crate::vanilla::progress::{Catalogue, Id, Progress, Timestamp};

pub(super) struct Player {
    pub(super) shared: Arc<Shared>,
    pub(super) uuid: Uuid,
    pub(super) progress: Progress,
    /// What `progress` was made from, and its version.
    pub(super) catalogue: Arc<Catalogue>,
    pub(super) version: u64,
    /// The last copy that a view took.
    pub(super) frozen: Option<Arc<Frozen>>,
}

/// The progress as a view holds it.
pub(super) struct Frozen {
    catalogue: Arc<Catalogue>,
    progress: Progress,
}

impl AdvancementReads for Frozen {
    fn state(&self, id: &str) -> Option<AdvancementState> {
        state(&self.catalogue, &self.progress, id)
    }
}

fn state(catalogue: &Catalogue, progress: &Progress, id: &str) -> Option<AdvancementState> {
    let (adv, _) = find(catalogue, id, None).ok()?;
    let criteria = catalogue.advancement(adv)?.criteria();
    let criteria = criteria
        .filter_map(|c| {
            let name = catalogue.criterion(c)?.name.to_string();
            let at = progress.obtained(c);
            Some((name, at.map(|t| t.epoch_seconds.saturating_mul(1000))))
        })
        .collect();
    Some(AdvancementState {
        done: progress.is_done(adv),
        criteria,
    })
}

impl Player {
    /// Only [`PlayerAdvancements::screen`] does this, once a tick after the plugins have run:
    /// after a reload forgot a plugin's advancements, they have added them again by then.
    ///
    /// Moves the progress to the catalogue that there is now. What the old one had and the
    /// new one does not is kept, as in the player's file.
    fn sync(&mut self) {
        if self.shared.book.version() == self.version {
            return;
        }
        let (version, catalogue) = self.shared.book.current();
        let saved = self.progress.to_json(&self.catalogue);
        match Progress::from_json(&catalogue, &saved) {
            Ok(progress) => {
                self.progress = progress;
                self.catalogue = catalogue;
            }
            Err(e) => {
                tracing::error!(
                    user.id = %self.uuid,
                    exception.message = %e,
                    "cannot move the advancements"
                );
            }
        }
        self.version = version;
    }
}

fn now(clock: &dyn Clock) -> Timestamp {
    let since = clock.wall().duration_since(SystemTime::UNIX_EPOCH);
    let seconds = since.map_or(0, |d| d.as_secs());
    Timestamp::utc(i64::try_from(seconds).unwrap_or(i64::MAX))
}

fn earned(catalogue: &Catalogue, advancement: AdvIdx) -> Option<Earned> {
    let a = catalogue.advancement(advancement)?;
    let announced = a.display.as_ref().filter(|d| d.announce_to_chat);
    Some(Earned {
        id: a.id.to_string(),
        announcement: announced.map(|d| Announcement {
            frame: match d.frame {
                Frame::Task => AdvancementFrame::Task,
                Frame::Challenge => AdvancementFrame::Challenge,
                Frame::Goal => AdvancementFrame::Goal,
            },
            title: d.title.clone(),
            description: d.description.clone(),
        }),
        experience: u32::try_from(a.rewards.experience).unwrap_or(0),
        recipes: a.rewards.recipes.iter().map(ToString::to_string).collect(),
        loot: a.rewards.loot.iter().map(ToString::to_string).collect(),
        function: a.rewards.function.as_ref().map(ToString::to_string),
    })
}

/// The advancement `id` and its criterion, when they exist.
fn find(
    catalogue: &Catalogue,
    id: &str,
    criterion: Option<&str>,
) -> Result<(AdvIdx, Option<CritIdx>), String> {
    let adv = Id::parse(id).ok().and_then(|id| catalogue.find(&id));
    let adv = adv.ok_or_else(|| format!("no advancement `{id}`"))?;
    let criterion = criterion
        .map(|name| {
            let found = catalogue.criterion_named(adv, name);
            found.ok_or_else(|| format!("`{id}` has no criterion `{name}`"))
        })
        .transpose()?;
    Ok((adv, criterion))
}

impl PlayerAdvancements for Player {
    fn happen(&mut self, doer: &Doer, deed: &Deed) -> Vec<Earned> {
        let catalogue = &self.catalogue;
        let clock = &*self.shared.clock;
        let mut completed = Vec::new();
        for event in facts::events(&self.shared.biomes, &self.shared.items, doer, deed) {
            // ponytail: conditions that only loot code could check stay undecided.
            let outcome = self
                .progress
                .handle(catalogue, &event, now(clock), &NoExternal);
            completed.extend(outcome.completed);
        }
        completed
            .into_iter()
            .filter_map(|a| earned(catalogue, a))
            .collect()
    }

    fn grant(&mut self, id: &str, criterion: Option<&str>) -> Result<Vec<Earned>, String> {
        self.sync();
        let catalogue = &self.catalogue;
        let (adv, criterion) = find(catalogue, id, criterion)?;
        let was = self.progress.is_done(adv);
        match criterion {
            Some(c) => {
                self.progress.grant(catalogue, c, now(&*self.shared.clock));
            }
            None => {
                self.progress
                    .grant_all(catalogue, adv, now(&*self.shared.clock));
            }
        }
        let completed = !was && self.progress.is_done(adv);
        Ok(completed
            .then(|| earned(catalogue, adv))
            .flatten()
            .into_iter()
            .collect())
    }

    fn revoke(&mut self, id: &str, criterion: Option<&str>) -> Result<bool, String> {
        self.sync();
        let (adv, criterion) = find(&self.catalogue, id, criterion)?;
        Ok(match criterion {
            Some(c) => self.progress.revoke(&self.catalogue, c),
            None => self.progress.revoke_all(&self.catalogue, adv),
        })
    }

    fn state(&self, id: &str) -> Option<AdvancementState> {
        // Not synced: a read must not change what a replay sees. A plugin's new
        // advancement is here from the next tick.
        state(&self.catalogue, &self.progress, id)
    }

    fn frozen(&mut self) -> Arc<dyn AdvancementReads> {
        let held = self.frozen.as_ref().filter(|f| {
            Arc::ptr_eq(&f.catalogue, &self.catalogue) && self.progress.unchanged_since(&f.progress)
        });
        let frozen = held.map_or_else(
            || {
                Arc::new(Frozen {
                    catalogue: Arc::clone(&self.catalogue),
                    progress: self.progress.clone(),
                })
            },
            Arc::clone,
        );
        self.frozen = Some(Arc::clone(&frozen));
        frozen
    }

    fn screen(&mut self) -> Option<AdvancementScreen> {
        self.sync();
        let update = self.progress.take_update(&self.catalogue)?;
        let items = &self.shared.items.table;
        Some(screen::screen(&self.catalogue, items, update))
    }

    fn save(&self) -> Result<(), String> {
        let shared = &self.shared;
        if let Some(memory) = &shared.memory {
            let mut memory = memory.lock().unwrap_or_else(PoisonError::into_inner);
            memory.insert(self.uuid, self.progress.to_json(&self.catalogue));
            return Ok(());
        }
        let Some(files) = shared.files.as_ref() else {
            return Ok(());
        };
        // A copy, so that the text is made where the file is written.
        let (progress, catalogue) = (self.progress.clone(), Arc::clone(&self.catalogue));
        files.write(self.uuid, Box::new(move || progress.to_json(&catalogue)))
    }
}
