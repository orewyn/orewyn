//! The end of a `fetch`, of a `find-points`, of a `locate-point` and of a `claim-point`: the chunks reach the reads, and the answers
//! reach the copy.

use crate::model::HostReply;
use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::LOCATE_REACH;
use crate::kernel::tick::State;
use crate::kernel::worlds::{Fetch, FindPoints, NearestPoint, PointsOp};

/// The sender of the answer.
const SENDER: &str = "host:blocks";
/// The sender of the answer of a search.
const POINTS: &str = "host:blocks/points";
/// The sender of the answer of a claim.
const CLAIMS: &str = "host:blocks/claims";

impl State {
    pub(crate) fn fetch_chunks(&mut self, fetch: Fetch) {
        let at: Vec<ChunkPos> = fetch
            .columns
            .iter()
            .map(|&[x, z]| ChunkPos { x, z })
            .collect();
        let found = match self.chunks.get(&fetch.world) {
            Some(chunks) => chunks.read_stored(&self.pool, &at),
            None => Err(format!("no world `{}`", fetch.world)),
        };
        let bytes = match found {
            Ok(found) => {
                let mut bytes = vec![0];
                bytes.extend(found.iter().map(|c| u8::from(c.is_some())));
                self.worlds
                    .publish_fetched(&fetch.world, found.into_iter().flatten());
                bytes
            }
            Err(why) => {
                if logs::admits(&fetch.plugin, Quote::Refusal) {
                    tracing::warn!(
                        plugin.id = %fetch.plugin,
                        minecraft.world.id = %logs::cut(&fetch.world),
                        exception.message = %logs::cut(&why),
                        "a fetch failed"
                    );
                }
                [&[1], why.as_bytes()].concat()
            }
        };
        self.host_reply(
            SENDER,
            HostReply {
                plugin: fetch.plugin,
                ticket: fetch.ticket,
                bytes,
            },
        );
    }

    pub(crate) fn points_asked(&mut self, op: PointsOp) {
        match op {
            PointsOp::Find(search) => self.find_points(search),
            PointsOp::Nearest(search) => self.locate_point(search),
            PointsOp::Claim {
                hold,
                plugin,
                ticket,
            } => {
                let claimed = self.claim_point(&hold.world, hold.mob, hold.pos);
                let bytes = vec![u8::from(claimed)];
                let reply = HostReply {
                    plugin,
                    ticket,
                    bytes,
                };
                self.host_reply(CLAIMS, reply);
            }
            PointsOp::Release(hold) => self.release_point_of(&hold.world, hold.mob, hold.pos),
        }
    }

    /// Takes what a `locate-point` needs of the loaded chunks and hands on the rest of it.
    fn locate_point(&self, search: NearestPoint) {
        let survey = self
            .chunks
            .get(&search.world)
            .and_then(|c| c.survey(search.center, LOCATE_REACH, search.wanted));
        let missing = format!("no blocks in `{}`", search.world);
        (search.then)(
            search.ticket,
            Box::new(move || survey.ok_or(missing)?.nearest()),
        );
    }

    /// Searches the points of interest of one world, loaded and stored, and answers.
    ///
    /// `ponytail:` stored points are read on the tick thread, as `fetch` and the search of a
    /// portal do. Upgrade path: the blocking pool, and an answer when it is done.
    fn find_points(&mut self, search: FindPoints) {
        let found = self
            .chunks
            .get(&search.world)
            .and_then(|c| c.survey(search.center, search.radius, search.wanted))
            .ok_or_else(|| format!("no blocks in `{}`", search.world))
            .and_then(crate::kernel::chunks::Survey::finish);
        let bytes = match found {
            Ok(points) => {
                let positions = points.iter().flat_map(|p| <[i32; 3]>::from(p.pos));
                let mut bytes = vec![0];
                bytes.extend(positions.flat_map(i32::to_le_bytes));
                bytes
            }
            Err(why) => {
                tracing::warn!(
                    plugin.id = %search.plugin,
                    minecraft.world.id = %search.world,
                    exception.message = %why,
                    "a search for points of interest failed"
                );
                [&[1], why.as_bytes()].concat()
            }
        };
        self.host_reply(
            POINTS,
            HostReply {
                plugin: search.plugin,
                ticket: search.ticket,
                bytes,
            },
        );
    }
}
