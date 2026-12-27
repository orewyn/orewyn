//! How one change alters the scoreboard and what the clients must be told of it.

use super::{MAX_OBJECTIVES, MAX_SCORES, Objective, Score, ScoreChange, Scoreboard};
use super::{ScoreboardUpdate as Update, Slot};

impl Scoreboard {
    /// Applies one change and says what the clients must be told.
    ///
    /// # Errors
    ///
    /// The objective is not there, a limit is reached or a trigger cannot be used. The
    /// scoreboard is then as it was.
    pub fn apply(&mut self, change: ScoreChange) -> Result<Vec<Update>, String> {
        let updates = self.change(change)?;
        self.changed = true;
        Ok(updates)
    }

    fn change(&mut self, change: ScoreChange) -> Result<Vec<Update>, String> {
        match change {
            ScoreChange::SetObjective(name, objective) => self.set_objective(name, objective),
            ScoreChange::RemoveObjective(name) => self.remove_objective(&name),
            ScoreChange::Score {
                holder,
                objective,
                value,
                add,
            } => self.change_score(holder, objective, |s| set_or_add(s, value, add)),
            ScoreChange::RemoveScore(holder, objective) => {
                Ok(self.remove_scores(&holder, objective.as_deref()))
            }
            ScoreChange::SetTrigger {
                holder,
                objective,
                enabled,
            } => {
                self.trigger(&objective)?;
                self.change_score(holder, objective, |s| s.enabled = enabled)
            }
            ScoreChange::TakeTrigger {
                holder,
                objective,
                value,
                add,
            } => self.take_trigger(holder, objective, value, add),
            ScoreChange::Display(slot, objective) => self.display(slot, objective),
            ScoreChange::Team(change) => {
                let updates = self.teams.apply(change)?.into_iter();
                Ok(updates.map(Update::Team).collect())
            }
        }
    }

    fn known(&self, objective: &str) -> Result<&Objective, String> {
        let found = self.objectives.get(objective);
        found.ok_or_else(|| format!("no objective `{objective}`"))
    }

    fn trigger(&self, objective: &str) -> Result<(), String> {
        if self.known(objective)?.trigger {
            Ok(())
        } else {
            Err(format!("`{objective}` is no trigger objective"))
        }
    }

    fn set_objective(&mut self, name: String, objective: Objective) -> Result<Vec<Update>, String> {
        if !self.objectives.contains_key(&name) && self.objectives.len() >= MAX_OBJECTIVES {
            return Err(format!("at most {MAX_OBJECTIVES} objectives"));
        }
        self.objectives.insert(name.clone(), objective.clone());
        Ok(if self.is_shown(&name) {
            vec![Update::Objective {
                name,
                objective,
                changed: true,
            }]
        } else {
            Vec::new()
        })
    }

    fn remove_objective(&mut self, name: &str) -> Result<Vec<Update>, String> {
        self.known(name)?;
        let shown = self.is_shown(name);
        self.objectives.remove(name);
        self.held -= self.scores.remove(name).map_or(0, |s| s.len());
        self.slots.retain(|_, o| o != name);
        // A client clears the slots of an objective that goes.
        Ok(if shown {
            vec![Update::Remove(name.to_owned())]
        } else {
            Vec::new()
        })
    }

    fn change_score(
        &mut self,
        holder: String,
        objective: String,
        change: impl FnOnce(&mut Score),
    ) -> Result<Vec<Update>, String> {
        self.known(&objective)?;
        let new = self.score(&holder, &objective).is_none();
        if new && self.held >= MAX_SCORES {
            return Err(format!("at most {MAX_SCORES} scores"));
        }
        self.held += usize::from(new);
        let scores = self.scores.entry(objective.clone()).or_default();
        let score = scores.entry(holder.clone()).or_default();
        change(score);
        let value = score.value;
        Ok(self.scored(holder, objective, Some(value)))
    }

    fn take_trigger(
        &mut self,
        holder: String,
        objective: String,
        value: i32,
        add: bool,
    ) -> Result<Vec<Update>, String> {
        self.trigger(&objective)?;
        if !self.score(&holder, &objective).is_some_and(|s| s.enabled) {
            return Err(format!("`{holder}` cannot use `{objective}` now"));
        }
        self.change_score(holder, objective, |s| {
            set_or_add(s, value, add);
            s.enabled = false;
        })
    }

    fn scored(&self, holder: String, objective: String, value: Option<i32>) -> Vec<Update> {
        if !self.is_shown(&objective) {
            return Vec::new();
        }
        vec![Update::Score {
            holder,
            objective,
            value,
        }]
    }

    fn remove_scores(&mut self, holder: &str, objective: Option<&str>) -> Vec<Update> {
        let mut gone = Vec::new();
        for (name, scores) in &mut self.scores {
            if objective.is_none_or(|o| o == name) && scores.remove(holder).is_some() {
                gone.push(name.clone());
            }
        }
        self.held -= gone.len();
        gone.into_iter()
            .flat_map(|o| self.scored(holder.to_owned(), o, None))
            .collect()
    }

    fn display(&mut self, slot: Slot, objective: Option<String>) -> Result<Vec<Update>, String> {
        if let Some(name) = &objective {
            self.known(name)?;
        }
        if self.slots.get(&slot) == objective.as_ref() {
            return Ok(Vec::new());
        }
        let mut updates = Vec::new();
        if let Some(name) = objective.as_deref().filter(|n| !self.is_shown(n)) {
            updates = self.introduce(name);
        }
        let old = match &objective {
            Some(name) => self.slots.insert(slot, name.clone()),
            None => self.slots.remove(&slot),
        };
        updates.push(Update::Display(slot, objective));
        if let Some(old) = old.filter(|o| !self.is_shown(o)) {
            updates.push(Update::Remove(old));
        }
        Ok(updates)
    }
}

/// Sets or adds, as vanilla's numbers that wrap around.
fn set_or_add(score: &mut Score, value: i32, add: bool) {
    score.value = if add {
        score.value.wrapping_add(value)
    } else {
        value
    };
}
