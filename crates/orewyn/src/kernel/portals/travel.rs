//! The way of one player through a portal: the destination is loaded first, as if a player
//! stood there, then the portal back is found or built and the player moved.

use crate::model::{PlayerCommand, WorldEffect};
use orewyn_shared::world::behaviour::{BlockView, Effect, Pos, TRAVEL};
use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::poi::poi_type;
use orewyn_shared::world::{ChunkPos, Dimension};

use super::{Kind, arrive::Entry, arrive::scaled, forcer};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::NETHER_PORTAL;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::tickets::TicketKind;

/// The ticks that a destination may take to load before the travel is given up.
const PATIENCE: u64 = 1200;
/// The chunks around the awaited one that must be loaded: a new portal is built up to 16 blocks
/// from its ideal place.
const RADIUS: i32 = 2;
/// Where an end portal leads (vanilla's `END_SPAWN_POINT`).
const END_SPAWN: Pos = [100, 50, 0];

#[derive(Debug, Clone, Copy)]
pub(super) enum Journey {
    Nether(Entry),
    End,
    /// Through an end gateway to its exit, in the same world.
    Gateway {
        exit: Pos,
        exact: bool,
    },
}

#[derive(Debug)]
pub(super) struct Travel {
    pub(super) to: String,
    pub(super) journey: Journey,
    /// Where the portal back should be.
    ideal: Pos,
    /// The position whose chunks are awaited.
    focus: Pos,
    since: u64,
}

impl Travel {
    /// The way through an end gateway, which stays in its world.
    pub(super) fn through_gateway(world: String, exit: Pos, exact: bool, since: u64) -> Self {
        Self {
            to: world,
            journey: Journey::Gateway { exit, exact },
            ideal: exit,
            focus: exit,
            since,
        }
    }

    pub(super) fn awaited(&self) -> (&str, ChunkPos) {
        (&self.to, ChunkPos::of_block(self.focus[0], self.focus[2]))
    }
}

impl State {
    /// Starts the way through a portal of `kind` at `block` to the world `to`.
    pub(super) fn depart(&mut self, player: EntityId, kind: Kind, block: Pos, to: &str) {
        // It may have died while a plugin decided.
        if self.deaths.is_dead(player) {
            return;
        }
        let Some((travel, home)) = self.plan(player, kind, block, to) else {
            return;
        };
        if home {
            // An end portal to any world but an End leads to its spawn point, which needs no
            // search.
            self.move_player(player, &travel.to);
            self.hear_travel(player);
            self.portals.visits.entry(player).or_default().cooldown = super::COOLDOWN;
        } else {
            self.portals.travels.insert(player, travel);
        }
    }

    fn plan(
        &mut self,
        player: EntityId,
        kind: Kind,
        block: Pos,
        to: &str,
    ) -> Option<(Travel, bool)> {
        // The portal back is looked for inside the destination's border.
        let bounds = self.border_of(to).bounds();
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        let dimension = self.chunks.get(to)?.dimension();
        let (journey, ideal, home) = match kind {
            Kind::End => (Journey::End, END_SPAWN, dimension != Dimension::END),
            Kind::Nether => {
                let at = *self.activity.positions.get(&player)?;
                let entry = Entry::new(chunks, block, at)?;
                let [x, y, z] = scaled([at.x, at.y, at.z], chunks.dimension(), dimension);
                let (cx, cz) = bounds.clamp(f64::from(x), f64::from(z));
                #[allow(clippy::cast_possible_truncation, reason = "inside the border")]
                let ideal = [cx.floor() as i32, y, cz.floor() as i32];
                (Journey::Nether(entry), ideal, false)
            }
        };
        let travel = Travel {
            to: to.to_owned(),
            journey,
            ideal,
            focus: ideal,
            since: self.tick,
        };
        Some((travel, home))
    }

    /// The traveller alone hears the portal that took them, as in vanilla.
    fn hear_travel(&mut self, player: EntityId) {
        let effect = Effect::Level {
            event: TRAVEL,
            data: 0,
        };
        let command = PlayerCommand::Effect(WorldEffect {
            pos: [0, 0, 0],
            at: [0.0; 3],
            effect,
            global: false,
            lasts: false,
        });
        self.send_command(player, command);
    }

    /// Moves every traveller whose destination is loaded.
    pub(super) fn arrive(&mut self) {
        let waiting: Vec<EntityId> = self.portals.travels.keys().copied().collect();
        for player in waiting {
            let Some(mut travel) = self.portals.travels.remove(&player) else {
                continue;
            };
            if !self.present(player) {
                continue;
            }
            let loaded = self.chunks.get(&travel.to).is_some_and(|c| {
                c.all_full(ChunkPos::of_block(travel.focus[0], travel.focus[2]), RADIUS)
            });
            let place = loaded.then(|| self.destination(&mut travel)).flatten();
            match place {
                Some((position, _)) if self.entities.all.contains_key(&player) => {
                    self.keep_at(&travel.to, TicketKind::Portal, position);
                    self.land_entity(player, position);
                }
                Some((position, turn)) => {
                    let look = self
                        .activity
                        .positions
                        .get(&player)
                        .map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
                    let look = match travel.journey {
                        // Vanilla turns an arrival in the End to the west.
                        Journey::End => [90.0, look[1]],
                        Journey::Nether(_) => [look[0] + turn, look[1]],
                        Journey::Gateway { .. } => look,
                    };
                    self.keep_at(&travel.to, TicketKind::Portal, position);
                    self.move_to(player, &travel.to, position, look);
                    if !matches!(travel.journey, Journey::Gateway { .. }) {
                        self.hear_travel(player);
                    }
                    self.portals.visits.entry(player).or_default().cooldown = super::COOLDOWN;
                }
                None if self.tick.saturating_sub(travel.since) < PATIENCE => {
                    self.portals.travels.insert(player, travel);
                }
                None => {
                    tracing::warn!(
                        minecraft.world.id = %travel.to,
                        "a portal destination did not load"
                    );
                }
            }
        }
    }

    /// Where the traveller arrives and how far it turns; `None` while another part of the
    /// destination has to be loaded, which the travel then awaits.
    fn destination(&mut self, travel: &mut Travel) -> Option<([f64; 3], f32)> {
        let bounds = self.border_of(&travel.to).bounds();
        let chunks = self.chunks.get_mut(&travel.to)?;
        let changed = self.blocks.changed.entry(travel.to.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        match travel.journey {
            Journey::Gateway { exit, exact } => {
                Some((super::exit_position(editor.chunks, exit, exact), 0.0))
            }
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

/// The nearest portal block, and of equally near ones the lowest.
fn closest(chunks: &WorldChunks, to: Pos, radius: i32, bounds: Bounds) -> Option<Pos> {
    let found = chunks.survey(to, radius, poi_type(NETHER_PORTAL).into_iter().collect())?;
    let found = found.finish().unwrap_or_else(|why| {
        tracing::error!(exception.message = %why, "stored portals were not read");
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
