//! What a matched command of a plugin means: which declaration it is and the
//! value of each argument, with players and positions resolved, so that no
//! plugin parses a line.

use crate::model::command::{ArgKind, CommandSpec, Invocation, Part, ticks};

use super::Source;
use super::block_arg;
use super::lookup::Away;
use crate::kernel::events::wire::{
    CommandCall, CommandEntity, CommandProfile, CommandSource, CommandValue,
};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The declaration of a plugin that wrote the syntax that matched, and how many of
    /// its optional arguments the syntax leaves out.
    pub(super) fn pattern_of(&self, spec: &CommandSpec, i: &Invocation) -> Option<(String, usize)> {
        let matched = spec.syntaxes.get(i.syntax)?;
        self.manifests()
            .find_map(|m| m.commands.get(&spec.name))?
            .syntaxes
            .iter()
            .find(|s| s.syntax == *matched)
            .map(|s| (s.pattern.clone(), s.omitted))
    }

    /// An entity or a player as a plugin command names it.
    fn command_entity(&self, id: EntityId) -> Option<CommandEntity> {
        let position = self.feet_of(id)?;
        if let Some(uuid) = self.player_id(id) {
            return Some(CommandEntity {
                uuid: uuid.to_string(),
                kind: "minecraft:player".to_owned(),
                position,
                player: Some(self.handles.ensure(id)),
            });
        }
        let e = self.entities.all.get(&id)?;
        Some(CommandEntity {
            uuid: e.uuid.to_string(),
            kind: format!("minecraft:{}", e.kind.info()?.name),
            position,
            player: None,
        })
    }

    /// The source as a plugin command sees it.
    fn command_source(&self, by: &Source) -> CommandSource {
        CommandSource {
            sender: by.player.map(|p| self.handles.ensure(p)),
            executor: by.executor.and_then(|e| self.command_entity(e)),
            world: by.world.clone(),
            position: by.position,
            rotation: by.rotation,
            level: by.level,
            heard: by.heard,
        }
    }

    /// The entities that a word means.
    fn command_entities(
        &self,
        by: &Source,
        kind: &ArgKind,
        word: &str,
    ) -> Result<CommandValue, String> {
        let found = self.find(by, kind, word)?;
        let found: Vec<_> = found
            .into_iter()
            .filter_map(|id| self.command_entity(id))
            .collect();
        if found.is_empty() {
            return Err("No entity was found".to_owned());
        }
        Ok(CommandValue::Entities(found))
    }

    /// The player that a word names, online or not. An empty error says nothing: the
    /// line waits for the name and runs again.
    fn command_profile(&mut self, word: &str) -> Result<CommandValue, String> {
        let online = self
            .players
            .values()
            .copied()
            .find(|p| self.player_name(*p).eq_ignore_ascii_case(word));
        let profile = if let Some(p) = online {
            CommandProfile {
                uuid: self.player_id(p).unwrap_or_default().to_string(),
                name: self.player_name(p),
                player: Some(self.handles.ensure(p)),
            }
        } else {
            match self.away(word) {
                Away::Known(uuid, name) => CommandProfile {
                    uuid: uuid.to_string(),
                    name,
                    player: None,
                },
                Away::Asked => return Err(String::new()),
                Away::Refused(why) => return Err(why),
            }
        };
        Ok(CommandValue::Profile(profile))
    }

    fn value(&mut self, by: &Source, kind: &ArgKind, text: &str) -> Result<CommandValue, String> {
        let not = |what: &str| format!("Not {what}: {text}");
        Ok(match kind {
            ArgKind::Int { .. } => {
                CommandValue::Int(text.parse().map_err(|_| not("a whole number"))?)
            }
            ArgKind::Bool => CommandValue::Bool(text == "true"),
            ArgKind::Position | ArgKind::BlockPos => {
                // As vanilla: a position is centred, a block position is a whole block.
                let at = self.vec3(by, text, matches!(kind, ArgKind::Position));
                CommandValue::Position(at.ok_or_else(|| not("a position"))?)
            }
            ArgKind::Player | ArgKind::Players => {
                let found = self.find(by, kind, text)?;
                if found.is_empty() {
                    return Err("No player was found".to_owned());
                }
                let handle = |p: EntityId| self.handles.ensure(p);
                CommandValue::Players(found.into_iter().map(handle).collect())
            }
            ArgKind::Decimal { .. } => {
                CommandValue::Decimal(text.parse().map_err(|_| not("a number"))?)
            }
            ArgKind::Duration => CommandValue::Duration(ticks(text)?),
            ArgKind::Entity | ArgKind::Entities => self.command_entities(by, kind, text)?,
            ArgKind::OfflinePlayer => self.command_profile(text)?,
            ArgKind::Item => {
                let item = self.inventories.data.table.get(text);
                let item = item.ok_or_else(|| format!("Unknown item '{text}'"))?;
                CommandValue::Text(item.name.clone())
            }
            ArgKind::World => {
                let id = text.strip_prefix("minecraft:").unwrap_or(text);
                let found = self
                    .worlds
                    .list()
                    .into_iter()
                    .find(|w| w == text || w == id);
                CommandValue::Text(found.ok_or_else(|| format!("Unknown dimension '{text}'"))?)
            }
            ArgKind::Block => {
                let registry = self.worlds.block_registry();
                let registry = registry.ok_or("This instance has no block registry")?;
                block_arg::state(&registry, text)?;
                CommandValue::Text(text.to_owned())
            }
            // A plugin's syntax takes no rotation.
            ArgKind::Word
            | ArgKind::Rotation
            | ArgKind::Text
            | ArgKind::Choice(_)
            | ArgKind::BlockPredicate
            | ArgKind::Structure
            | ArgKind::Biome
            | ArgKind::Poi => CommandValue::Text(text.to_owned()),
        })
    }

    /// The call of a matched command of a plugin.
    ///
    /// # Errors
    ///
    /// What the sender is told when an argument names nothing.
    pub(super) fn call_of(
        &mut self,
        by: &Source,
        spec: &CommandSpec,
        i: &Invocation,
    ) -> Result<Option<CommandCall>, String> {
        let Some((pattern, omitted)) = self.pattern_of(spec, i) else {
            return Ok(None);
        };
        let mut args = Vec::new();
        for part in spec.syntaxes.get(i.syntax).into_iter().flatten() {
            if let Part::Arg { name, kind, .. } = part {
                args.push(self.value(by, kind, i.arg(name))?);
            }
        }
        args.extend(std::iter::repeat_n(CommandValue::Absent, omitted));
        let source = self.command_source(by);
        Ok(Some(CommandCall {
            pattern,
            args,
            source,
        }))
    }

    /// The call that a player's line makes now, if it is a plugin's command
    /// that the player may run and every argument names something.
    pub(crate) fn command_call(&mut self, player: EntityId, line: &str) -> Option<CommandCall> {
        self.call_from(&self.source(Some(player)), line)
    }

    /// The same for a line that a click on the sign at `pos` runs.
    pub(crate) fn sign_command_call(
        &mut self,
        player: EntityId,
        pos: [i32; 3],
        line: &str,
    ) -> Option<CommandCall> {
        self.call_from(&self.sign_source(player, pos), line)
    }

    fn call_from(&mut self, source: &Source, line: &str) -> Option<CommandCall> {
        let found = self.parse_command(source, line).ok()?;
        let call = self.call_of(source, &found.spec, &found.invocation);
        // A name to look up is asked for when the line runs.
        // `ponytail:` a sign's plugin command that names a player whom no one has seen
        // does nothing. Upgrade path: that of `wait_for_name`.
        self.forget_wanted_name();
        call.ok().flatten()
    }
}
