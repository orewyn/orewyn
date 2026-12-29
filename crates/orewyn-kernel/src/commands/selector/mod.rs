//! Which entities a name, a UUID or a selector means, as vanilla finds them
//! ([commands guide](../../../../../docs/guides/commands.md#selectors)).

mod seen;
mod select;

use crate::model::command::{ArgKind, Invocation};
use crate::model::selector::{self, Base};

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(super) use select::size;

/// The operator level that selectors need, as vanilla's.
const SELECTOR_LEVEL: u8 = 2;

impl State {
    /// What a name or a UUID means.
    fn named_entity(&self, word: &str) -> Vec<EntityId> {
        if let Ok(uuid) = uuid::Uuid::parse_str(word) {
            let player = self.players.get(&uuid).copied();
            let other = || {
                let of = |(&id, e): (&EntityId, &crate::kernel::entities::Entity)| {
                    (e.uuid == uuid).then_some(id)
                };
                self.entities.all.iter().find_map(of)
            };
            return player.or_else(other).into_iter().collect();
        }
        self.players
            .values()
            .copied()
            .filter(|p| self.player_name(*p).eq_ignore_ascii_case(word))
            .collect()
    }

    /// The entities that the word of an argument of `kind` means; an empty list is no error.
    ///
    /// # Errors
    ///
    /// A selector that is wrong, that the sender may not use, or that may find what the
    /// argument does not take.
    pub(in crate::commands) fn find(
        &self,
        by: &Source,
        kind: &ArgKind,
        word: &str,
    ) -> Result<Vec<EntityId>, String> {
        if !word.starts_with('@') {
            return Ok(self.named_entity(word));
        }
        if by.level < SELECTOR_LEVEL {
            return Err("Selector not allowed".to_owned());
        }
        let s = selector::parse(word)?;
        let one = matches!(
            kind,
            ArgKind::Player | ArgKind::Entity | ArgKind::ScoreHolder
        );
        if one && s.many() {
            let what = if *kind == ArgKind::Player {
                "player"
            } else {
                "entity"
            };
            return Err(format!(
                "Only one {what} is allowed, but the provided selector allows more than one"
            ));
        }
        if matches!(kind, ArgKind::Player | ArgKind::Players)
            && s.includes_entities()
            && s.base != Base::Executor
        {
            return Err(
                "Only players may be affected by this command, but the provided selector \
                 includes entities"
                    .to_owned(),
            );
        }
        let mut found = self.select(by, &s)?;
        if matches!(kind, ArgKind::Player | ArgKind::Players) {
            found.retain(|id| self.player_mode(*id).is_some());
        }
        Ok(found)
    }

    /// The player that runs the command, if a player does.
    pub(in crate::commands) fn player_executor(&self, by: &Source) -> Option<EntityId> {
        by.executor.filter(|&e| self.uuid_of(e).is_some())
    }

    /// The players that `targets` names, or else the one that runs the command; the sender
    /// is told when there is neither.
    pub(in crate::commands) fn targets_or_self(
        &mut self,
        by: &Source,
        i: &Invocation,
    ) -> Vec<EntityId> {
        if let Some(word) = i.args.get("targets") {
            return self.targets(by, word);
        }
        let player = self.player_executor(by);
        if player.is_none() {
            self.reply(by, "A player is required to run this command here");
        }
        player.into_iter().collect()
    }

    /// [`Self::find`] for a command that needs at least one: the sender is told when there is
    /// none, or why the word is wrong.
    pub(in crate::commands) fn some_of(
        &mut self,
        by: &Source,
        kind: &ArgKind,
        word: &str,
    ) -> Vec<EntityId> {
        let what = match kind {
            ArgKind::Player | ArgKind::Players => "player",
            _ => "entity",
        };
        match self.find(by, kind, word) {
            Ok(found) if !found.is_empty() => found,
            Ok(_) => {
                self.reply(by, &format!("No {what} was found"));
                Vec::new()
            }
            Err(why) => {
                self.reply(by, &why);
                Vec::new()
            }
        }
    }

    /// The players that the word of a `players` argument means.
    pub(in crate::commands) fn targets(&mut self, by: &Source, word: &str) -> Vec<EntityId> {
        self.some_of(by, &ArgKind::Players, word)
    }
}
