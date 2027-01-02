//! The value of each argument of a plugin command, as the source sees it, with
//! players, entities, positions and messages resolved.

use crate::model::command::{ArgKind, ticks};

use super::Source;
use super::block_arg;
use super::lookup::Away;
use crate::kernel::events::wire::{CommandEntity, CommandProfile, CommandSource, CommandValue};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// An entity or a player as a plugin command names it.
    fn command_entity(&self, id: EntityId) -> Option<CommandEntity> {
        let (world, position, rotation) = self.place_of(id)?;
        if let Some(uuid) = self.player_id(id) {
            return Some(CommandEntity {
                uuid: uuid.to_string(),
                kind: "minecraft:player".to_owned(),
                position,
                world,
                rotation,
                player: Some(self.handles.ensure(id)),
            });
        }
        let (uuid, kind) = match self.entities.all.get(&id) {
            Some(e) => (e.uuid, e.kind.info()?.name),
            None => self.chunked(id).map(|c| (c.uuid, c.kind))?,
        };
        Some(CommandEntity {
            uuid: uuid.to_string(),
            kind: format!("minecraft:{kind}"),
            position,
            world,
            rotation,
            player: None,
        })
    }

    /// The source as a plugin command sees it.
    pub(super) fn command_source(&self, by: &Source) -> CommandSource {
        CommandSource {
            sender: by.player.and_then(|p| self.command_entity(p)),
            executor: by.executor.and_then(|e| self.command_entity(e)),
            world: by.world.clone(),
            position: by.position,
            rotation: by.rotation,
            eyes: by.eyes,
            level: by.level,
            origin: by.origin(),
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

    /// The names under which the scoreboard keeps the holders that a word means, as
    /// vanilla's score holder argument: `*` is everyone with a score, and a word that
    /// means no entity is the name itself.
    fn command_holders(
        &self,
        by: &Source,
        kind: &ArgKind,
        word: &str,
    ) -> Result<CommandValue, String> {
        let names = if word == "*" {
            // As vanilla, one holder is never everyone.
            match kind {
                ArgKind::ScoreHolders => self.worlds.scoreboard()?.holders(),
                _ => Vec::new(),
            }
        } else if word.starts_with('#') {
            vec![word.to_owned()]
        } else {
            let found = self.find(by, kind, word)?;
            let found: Vec<_> = found
                .into_iter()
                .filter_map(|id| self.score_holder(id))
                .collect();
            match found.is_empty() {
                true if word.starts_with('@') => return Err("No entity was found".to_owned()),
                true => vec![word.to_owned()],
                false => found,
            }
        };
        if names.is_empty() {
            return Err("No relevant score holders could be found".to_owned());
        }
        Ok(CommandValue::Holders(names))
    }

    /// The players that a word means, online or not: those that a selector finds, or
    /// else the one of that name. An empty error says nothing: the line waits for the
    /// name and runs again.
    fn command_profiles(&mut self, by: &Source, word: &str) -> Result<CommandValue, String> {
        let online: Vec<EntityId> = if word.starts_with('@') {
            let found = self.find(by, &ArgKind::Players, word)?;
            if found.is_empty() {
                return Err("No player was found".to_owned());
            }
            found
        } else {
            let mut players = self.players.values().copied();
            let named = players.find(|p| self.player_name(*p).eq_ignore_ascii_case(word));
            named.into_iter().collect()
        };
        let profiles = if online.is_empty() {
            let (uuid, name) = match self.away(word) {
                Away::Known(uuid, name) => (uuid, name),
                Away::Asked => return Err(String::new()),
                Away::Refused(why) => return Err(why),
            };
            vec![CommandProfile {
                uuid: uuid.to_string(),
                name,
                player: None,
            }]
        } else {
            let profile = |p| CommandProfile {
                uuid: self.player_id(p).unwrap_or_default().to_string(),
                name: self.player_name(p),
                player: Some(self.handles.ensure(p)),
            };
            online.into_iter().map(profile).collect()
        };
        Ok(CommandValue::Profiles(profiles))
    }

    pub(super) fn value(
        &mut self,
        by: &Source,
        kind: &ArgKind,
        text: &str,
    ) -> Result<CommandValue, String> {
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
            ArgKind::OfflinePlayer => self.command_profiles(by, text)?,
            ArgKind::ScoreHolder | ArgKind::ScoreHolders => self.command_holders(by, kind, text)?,
            ArgKind::Item => {
                // The plugin reads the components; the instance knows the item.
                let at = text.find('[').unwrap_or(text.len());
                let (id, components) = text.split_at(at);
                let item = self.inventories.data.table.get(id);
                let item = item.ok_or_else(|| format!("Unknown item '{id}'"))?;
                CommandValue::Text(format!("{}{components}", item.name))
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
            ArgKind::Rotation
            | ArgKind::Angle
            | ArgKind::Vec2
            | ArgKind::ColumnPos
            | ArgKind::IntRange
            | ArgKind::FloatRange
            | ArgKind::Swizzle
            | ArgKind::Id
            | ArgKind::Resource(_)
            | ArgKind::ResourceOrTag(_)
            | ArgKind::Uuid
            | ArgKind::Quoted
            | ArgKind::Component
            | ArgKind::Nbt
            | ArgKind::NbtTag
            | ArgKind::Message => self.typed_value(by, kind, text)?,
            ArgKind::Word
            | ArgKind::Text
            | ArgKind::NbtPath
            | ArgKind::ItemPredicate
            | ArgKind::Slot
            | ArgKind::Slots
            | ArgKind::Particle
            | ArgKind::Choice(_)
            | ArgKind::BlockPredicate
            | ArgKind::Structure
            | ArgKind::Biome
            | ArgKind::Poi => CommandValue::Text(text.to_owned()),
        })
    }
}
