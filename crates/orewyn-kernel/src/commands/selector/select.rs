//! The entities that a selector finds among all of them.

use crate::model::GameMode;
use crate::model::selector::{Base, Check, Filter, Selector, Sort};

use super::super::Source;
use super::super::source::wrap;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The width and height that a box of `dx`, `dy` and `dz` meets.
///
/// `ponytail:` the sizes of the few types that orewyn holds today; every other type counts
/// as a point. Upgrade path: the entity sizes of the registry, with the mobs of 0.3.0.
pub(in crate::commands) fn size(kind: EntityKind) -> [f64; 2] {
    match kind.info().map(|k| k.name) {
        Some("player") => [0.6, 1.8],
        Some("item") => [0.25, 0.25],
        Some("experience_orb") => [0.5, 0.5],
        Some("falling_block") => [0.98, 0.98],
        _ => [0.0, 0.0],
    }
}

/// What a selector reads of one entity.
struct Seen {
    id: EntityId,
    kind: EntityKind,
    world: String,
    position: [f64; 3],
    /// `[yaw, pitch]`.
    rotation: [f32; 2],
}

/// The distance squared between two points.
fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

/// Whether the box of an entity meets the box of `dx`, `dy` and `dz` at `origin`.
fn in_box(seen: &Seen, origin: [f64; 3], delta: [Option<f64>; 3]) -> bool {
    if delta.iter().all(Option::is_none) {
        return true;
    }
    let [width, height] = size(seen.kind);
    let half = [width / 2.0, 0.0, width / 2.0];
    let extent = [width, height, width];
    (0..3).all(|i| {
        let d = delta[i].unwrap_or(0.0);
        let (low, high) = (origin[i] + d.min(0.0), origin[i] + d.max(0.0) + 1.0);
        let min = seen.position[i] - half[i];
        min < high && min + extent[i] > low
    })
}

impl State {
    /// Every player in the order in which they joined, then every other entity.
    fn seen(&self) -> Vec<Seen> {
        let player = EntityKind::by_name("player");
        let mut players: Vec<EntityId> = self.players.values().copied().collect();
        players.sort_unstable();
        let players = players.into_iter().filter_map(|id| {
            let p = self.activity.positions.get(&id)?;
            Some(Seen {
                id,
                kind: player?,
                world: self.members.get(&id)?.clone(),
                position: p.block(),
                rotation: [p.yaw, p.pitch],
            })
        });
        // `ponytail:` falling blocks and the NPCs of plugins are not in the entity list, so
        // no selector finds them. Upgrade path: one list of every entity.
        let others = self.entities.all.iter().map(|(&id, e)| Seen {
            id,
            kind: e.kind,
            world: e.world().clone(),
            position: e.position,
            rotation: e.rotation,
        });
        // Selectors keep the order of the IDs, over all worlds.
        let mut others: Vec<Seen> = others.collect();
        others.sort_unstable_by_key(|seen| seen.id);
        players.chain(others).collect()
    }

    /// The name of an entity, as chat and `name=` have it.
    pub(crate) fn entity_name(&self, id: EntityId) -> String {
        let named = self
            .entities
            .all
            .get(&id)
            .and_then(crate::kernel::entities::Entity::custom_name);
        if let Some(name) = named {
            // `ponytail:` the words of the name, without its colour and style. Upgrade path:
            // a `Text` in the death message and the command feedback.
            return name.to_plain();
        }
        match self.entities.all.get(&id).and_then(|e| e.kind.info()) {
            // `ponytail:` the ID in words, not the translated name of the item or the mob.
            // Upgrade path: a translatable span.
            Some(kind) => {
                let word = |w: &str| {
                    let mut c = w.chars();
                    c.next()
                        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
                };
                kind.name.split('_').map(word).collect::<Vec<_>>().join(" ")
            }
            None => self.player_name(id),
        }
    }

    pub(super) fn player_mode(&self, id: EntityId) -> Option<GameMode> {
        self.players.values().find(|p| **p == id)?;
        let handle = self.handles.ensure(id);
        self.worlds.client(handle).ok().map(|c| c.mode)
    }

    fn of_type(&self, kind: EntityKind, wanted: &str) -> Result<bool, String> {
        let Some(info) = kind.info() else {
            return Ok(false);
        };
        let id = format!("minecraft:{}", info.name);
        if let Some(tag) = wanted.strip_prefix('#') {
            let tagged = self.commands.entity_tags.get(tag);
            return tagged
                .map(|t| t.contains(&id))
                .ok_or_else(|| format!("Unknown entity type tag '{tag}'"));
        }
        let name = wanted.strip_prefix("minecraft:");
        if name.and_then(EntityKind::by_name).is_none() {
            return Err(format!("Invalid or unknown entity type '{wanted}'"));
        }
        Ok(id == wanted)
    }

    /// Whether an entity meets one condition, `!` not yet applied.
    fn meets(&self, seen: &Seen, filter: &Filter) -> Result<bool, String> {
        Ok(match filter {
            Filter::Name(name) => self.entity_name(seen.id) == *name,
            Filter::Type(wanted) => self.of_type(seen.kind, wanted)?,
            Filter::GameMode(mode) => self.player_mode(seen.id).is_some_and(|m| m.name() == mode),
            Filter::Level(range) => {
                let player = self.player_mode(seen.id).is_some();
                player && range.holds(f64::from(self.experience(seen.id).level))
            }
            Filter::Pitch(range) => range.holds_angle(f64::from(wrap(f64::from(seen.rotation[1])))),
            Filter::Yaw(range) => range.holds_angle(f64::from(wrap(f64::from(seen.rotation[0])))),
            Filter::Tag(tag) if tag.is_empty() => self.entities.tags.of(seen.id).next().is_none(),
            Filter::Tag(tag) => self.entities.tags.has(seen.id, tag),
            Filter::Scores(ranges) => {
                let holder = self.score_holder(seen.id);
                holder.is_some_and(|h| self.worlds.has_scores(&h, ranges))
            }
            Filter::Team(team) => {
                let holder = self.score_holder(seen.id);
                holder.is_some_and(|h| self.worlds.in_team(&h, team))
            }
        })
    }

    /// The name under which the scoreboard keeps an entity: a player's name, or a UUID.
    pub(in crate::commands) fn score_holder(&self, id: EntityId) -> Option<String> {
        match self.entities.all.get(&id) {
            Some(entity) => Some(entity.uuid.to_string()),
            None => Some(self.player_name(id)).filter(|name| !name.is_empty()),
        }
    }

    fn passes(&self, seen: &Seen, checks: &[Check]) -> Result<bool, String> {
        for check in checks {
            // `!` of an option that only players have still takes players only.
            let player_only = matches!(check.filter, Filter::GameMode(_) | Filter::Level(_));
            if player_only && self.player_mode(seen.id).is_none() {
                return Ok(false);
            }
            if self.meets(seen, &check.filter)? == check.not {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The entities that a selector finds, in its order.
    pub(super) fn select(&self, by: &Source, s: &Selector) -> Result<Vec<EntityId>, String> {
        let origin = [0, 1, 2].map(|i| s.origin[i].unwrap_or(by.position[i]));
        let player = EntityKind::by_name("player");
        let players_only = matches!(s.base, Base::Players | Base::Nearest | Base::Random);
        // As vanilla, `@e` and `@n` find no dead player; `@a`, `@p` and `@r` do.
        let living_only = matches!(s.base, Base::Entities | Base::NearestEntity);
        let mut found = Vec::new();
        for seen in self.seen() {
            if living_only && self.deaths.is_dead(seen.id) {
                continue;
            }
            let kept = match s.base {
                Base::Executor => by.executor == Some(seen.id),
                _ => !players_only || Some(seen.kind) == player,
            };
            let near = !s.in_one_world()
                || (seen.world == by.world
                    && s.distance
                        .is_none_or(|d| d.holds_squared(squared(seen.position, origin)))
                    && in_box(&seen, origin, s.delta));
            if kept && near && self.passes(&seen, &s.checks)? {
                found.push(seen);
            }
        }
        let away = |seen: &Seen| squared(seen.position, origin);
        match s.sort {
            Sort::Arbitrary => {}
            Sort::Nearest => found.sort_by(|a, b| away(a).total_cmp(&away(b))),
            Sort::Furthest => found.sort_by(|a, b| away(b).total_cmp(&away(a))),
            Sort::Random => shuffle(&mut found),
        }
        found.truncate(s.limit.unwrap_or(usize::MAX));
        Ok(found.into_iter().map(|s| s.id).collect())
    }
}

/// Fisher-Yates.
fn shuffle<T>(list: &mut [T]) {
    let mut bytes = [0; 8];
    for i in (1..list.len()).rev() {
        // Without randomness the order stays.
        if getrandom::fill(&mut bytes).is_err() {
            return;
        }
        let j = u64::from_le_bytes(bytes) % (i as u64 + 1);
        list.swap(i, usize::try_from(j).unwrap_or(0));
    }
}
