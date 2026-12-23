//! The way of one player through a portal: the destination is loaded first, as if a player
//! stood there, then the portal back is found or built and the player moved.

use orewyn_world::behaviour::{BlockView, Pos};
use orewyn_world::border::Bounds;
use orewyn_world::game_rules::ALLOW_ENTERING_NETHER_USING_PORTALS;
use orewyn_world::poi::poi_type;
use orewyn_world::{ChunkPos, Dimension};

use super::arrive::Entry;
use super::{Kind, forcer};
use crate::blocks::write::Editor;
use crate::chunks::NETHER_PORTAL;
use crate::chunks::WorldChunks;
use crate::store::EntityId;
use crate::tick::State;

/// The ticks that a destination may take to load before the travel is given up.
const PATIENCE: u64 = 1200;
/// The chunks around the awaited one that must be loaded: a new portal is built up to 16 blocks
/// from its ideal place.
const RADIUS: i32 = 2;
/// Where an end portal leads (vanilla's `END_SPAWN_POINT`).
const END_SPAWN: Pos = [100, 50, 0];
/// The farthest block that a scaled position can name.
const BORDER: f64 = 29_999_872.0;

#[derive(Debug, Clone, Copy)]
enum Journey {
    Nether(Entry),
    End,
}

#[derive(Debug)]
pub(super) struct Travel {
    to: String,
    journey: Journey,
    /// Where the portal back should be.
    ideal: Pos,
    /// The position whose chunks are awaited.
    focus: Pos,
    since: u64,
}

impl Travel {
    pub(super) fn awaited(&self) -> (&str, ChunkPos) {
        (&self.to, ChunkPos::of_block(self.focus[0], self.focus[2]))
    }
}

/// Vanilla's coordinate scale: a block in the Nether is eight elsewhere.
fn scale(dimension: Dimension) -> f64 {
    if dimension == Dimension::NETHER {
        8.0
    } else {
        1.0
    }
}

/// The ideal place of the portal back, from where a player is in the source world.
fn scaled([x, y, z]: [f64; 3], from: Dimension, to: Dimension) -> Pos {
    let factor = scale(from) / scale(to);
    #[allow(clippy::cast_possible_truncation, reason = "clamped first")]
    let block = |v: f64| v.clamp(-BORDER, BORDER).floor() as i32;
    [block(x * factor), block(y), block(z * factor)]
}

impl State {
    /// Starts the way through a portal of `kind` at `block`. A world with no linked world
    /// leads nowhere.
    pub(super) fn depart(&mut self, player: EntityId, kind: Kind, block: Pos) {
        let Some((travel, home)) = self.plan(player, kind, block) else {
            return;
        };
        if home {
            // The way back from the End leads to the spawn point, which needs no search.
            self.move_player(player, &travel.to);
            self.portals.visits.entry(player).or_default().cooldown = super::COOLDOWN;
        } else {
            self.portals.travels.insert(player, travel);
        }
    }

    fn plan(&mut self, player: EntityId, kind: Kind, block: Pos) -> Option<(Travel, bool)> {
        let world = self.members.get(&player)?.clone();
        let links = self.chunks.get(&world)?.links();
        let to = match kind {
            Kind::Nether => links.nether.clone(),
            Kind::End => links.end.clone(),
        }?;
        // The portal back is looked for inside the destination's border.
        let bounds = self.border_of(&to).bounds();
        let world = &world;
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        let chunks = self.chunks.get(world)?;
        let dimension = self.chunks.get(&to)?.dimension();
        if dimension == Dimension::NETHER && !rules.bool(ALLOW_ENTERING_NETHER_USING_PORTALS) {
            return None;
        }
        let (journey, ideal, home) = match kind {
            Kind::End => (
                Journey::End,
                END_SPAWN,
                chunks.dimension() == Dimension::END,
            ),
            Kind::Nether => {
                let at = *self.parts.positions.get(&player)?;
                let entry = Entry::new(chunks, block, at)?;
                let [x, y, z] = scaled([at.x, at.y, at.z], chunks.dimension(), dimension);
                let (cx, cz) = bounds.clamp(f64::from(x), f64::from(z));
                #[allow(clippy::cast_possible_truncation, reason = "inside the border")]
                let ideal = [cx.floor() as i32, y, cz.floor() as i32];
                (Journey::Nether(entry), ideal, false)
            }
        };
        let travel = Travel {
            to,
            journey,
            ideal,
            focus: ideal,
            since: self.tick,
        };
        Some((travel, home))
    }

    /// Moves every traveller whose destination is loaded.
    pub(super) fn arrive(&mut self) {
        let waiting: Vec<EntityId> = self.portals.travels.keys().copied().collect();
        for player in waiting {
            let Some(mut travel) = self.portals.travels.remove(&player) else {
                continue;
            };
            let loaded = self.chunks.get(&travel.to).is_some_and(|c| {
                c.all_full(ChunkPos::of_block(travel.focus[0], travel.focus[2]), RADIUS)
            });
            let place = loaded.then(|| self.destination(&mut travel)).flatten();
            match place {
                Some((position, turn)) => {
                    let look = self
                        .parts
                        .positions
                        .get(&player)
                        .map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
                    let look = match travel.journey {
                        // Vanilla turns an arrival in the End to the west.
                        Journey::End => [90.0, look[1]],
                        Journey::Nether(_) => [look[0] + turn, look[1]],
                    };
                    self.move_to(player, &travel.to, position, look);
                    self.portals.visits.entry(player).or_default().cooldown = super::COOLDOWN;
                }
                None if self.tick.saturating_sub(travel.since) < PATIENCE => {
                    self.portals.travels.insert(player, travel);
                }
                None => tracing::warn!(world = %travel.to, "a portal destination did not load"),
            }
        }
    }

    /// Where the traveller arrives and how far it turns; `None` while another part of the
    /// destination has to be loaded, which the travel then awaits.
    fn destination(&mut self, travel: &mut Travel) -> Option<([f64; 3], f32)> {
        let bounds = self.border_of(&travel.to).bounds();
        let chunks = self.chunks.get_mut(&travel.to)?;
        let changed = self.blocks.changed.entry(travel.to.clone()).or_default();
        let mut editor = Editor { chunks, changed };
        match travel.journey {
            Journey::End => {
                forcer::end_platform(&mut editor, END_SPAWN);
                let [x, y, z] = END_SPAWN;
                Some((
                    [f64::from(x) + 0.5, f64::from(y - 1), f64::from(z) + 0.5],
                    0.0,
                ))
            }
            Journey::Nether(entry) => {
                let radius = if editor.chunks.dimension() == Dimension::NETHER {
                    16
                } else {
                    128
                };
                let found = closest(editor.chunks, travel.ideal, radius, bounds);
                let ideal = ChunkPos::of_block(travel.ideal[0], travel.ideal[2]);
                let focus = ChunkPos::of_block(travel.focus[0], travel.focus[2]);
                let block = match found {
                    Some(block) if editor.chunks.state(block).is_some() => block,
                    Some(block) => {
                        travel.focus = block;
                        return None;
                    }
                    None if focus == ideal => {
                        forcer::create(&mut editor, travel.ideal, entry.axis_x())?
                    }
                    None => {
                        travel.focus = travel.ideal;
                        return None;
                    }
                };
                entry.exit(editor.chunks, block)
            }
        }
    }
}

/// The nearest portal block, and of equally near ones the lowest (vanilla's
/// `findClosestPortalPosition`).
fn closest(chunks: &WorldChunks, to: Pos, radius: i32, bounds: Bounds) -> Option<Pos> {
    let found = chunks.survey(to, radius, poi_type(NETHER_PORTAL).into_iter().collect())?;
    let found = found.finish().unwrap_or_else(|why| {
        tracing::error!("stored portals were not read: {why}");
        Vec::new()
    });
    let inside = found
        .into_iter()
        .map(|p| p.pos)
        .filter(|[x, _, z]| bounds.contains(f64::from(*x), f64::from(*z), 0.0));
    inside.min_by_key(|p| {
        let distance: i64 = p
            .iter()
            .zip(to)
            .map(|(a, b)| i64::from(a.abs_diff(b)).pow(2))
            .sum();
        (distance, p[1], p[0], p[2])
    })
}
