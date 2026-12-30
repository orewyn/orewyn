//! `/place structure` of a generator that is slow, a plugin: it says which chunks its structure
//! covers, is given a copy of them and builds the structure, each beside the ticks
//! ([ADR-0584](../../../../docs/adr/ADR-0584-plugin-generators-get-their-world-and-time.md)).

use std::sync::mpsc::{Receiver, sync_channel};

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView as _, Built, Snapshot};

use super::Source;
use super::place::Order;
use crate::kernel::tick::State;
use crate::model::Input;

/// The most chunks that a plugin may ask to see: a structure is far smaller, and the copy
/// is made on the tick.
const MAX_CHUNKS: i64 = 1024;
/// The most placements that wait at once.
const MAX_WAITING: usize = 4;

type Area = Option<(ChunkPos, ChunkPos)>;

/// What a thread of a placement gives.
enum Step {
    Area(Result<Area, String>),
    Built(Result<Option<Built>, String>),
}

/// A placement that waits for a thread.
struct Placing {
    ticket: u64,
    by: Source,
    order: Order,
    next: Receiver<Step>,
    /// A step that arrived and has not run.
    arrived: Option<Step>,
    reply: super::Reply,
}

/// The placements that run.
#[derive(Default)]
pub(crate) struct Placements {
    ticket: u64,
    waiting: Vec<Placing>,
}

impl Placements {
    /// Gives `reply` to the placement that started last; back if there is none.
    pub(super) fn hold(&mut self, ticket: u64, reply: super::Reply) {
        if let Some(placing) = self.waiting.iter_mut().find(|p| p.ticket == ticket) {
            placing.reply = reply;
        }
    }
}

/// Runs `work` on a thread of its own and gives its answer to the channel.
fn start(work: impl FnOnce() -> Step + Send + 'static) -> Result<Receiver<Step>, String> {
    let (tx, rx) = sync_channel(1);
    crate::kernel::tick::pool::spawn_thread("orewyn-place", move || {
        // The instance may have stopped waiting.
        let _ = tx.send(work());
    })
    .map_err(|e| format!("The placement did not start: {e}"))?;
    Ok(rx)
}

fn area_of(order: &Order) -> Result<Area, String> {
    let Order {
        generator,
        world,
        structure,
        at,
    } = order;
    generator.place_area(world, structure, (*at).into())
}

/// The chunks between two corners; refuses an area that is too big.
fn positions((low, high): (ChunkPos, ChunkPos)) -> Result<Vec<ChunkPos>, String> {
    let side = |a: i32, b: i32| (i64::from(b) - i64::from(a) + 1).clamp(0, MAX_CHUNKS + 1);
    if side(low.x, high.x) * side(low.z, high.z) > MAX_CHUNKS {
        return Err("The structure is too big to place".to_owned());
    }
    Ok((low.x..=high.x)
        .flat_map(|x| (low.z..=high.z).map(move |z| ChunkPos { x, z }))
        .collect())
}

impl State {
    /// The loaded chunks of an area of `world`.
    fn copy_of(&self, world: &str, area: (ChunkPos, ChunkPos)) -> Result<Snapshot, String> {
        let chunks = self.chunks.get(world).ok_or(super::place::UNLOADED)?;
        let found = positions(area)?.into_iter().filter_map(|p| chunks.full(p));
        Ok(Snapshot::new(found, chunks.dimension_type()))
    }

    /// Places now, for a function, which goes on with its next line.
    pub(super) fn place_now(&mut self, by: &Source, order: &Order) -> Result<(), String> {
        let area = area_of(order)?.ok_or(FAILED)?;
        let around = self.copy_of(&by.world, area)?;
        let built = order.generator.place_copied(
            &order.world,
            &order.structure,
            order.at.into(),
            &around,
        )?;
        self.placed(by, order, built)
    }

    /// Starts a placement whose answer comes later.
    pub(super) fn place_beside(&mut self, by: &Source, order: Order) -> Result<(), String> {
        if self.placements.waiting.len() >= MAX_WAITING {
            return Err("Too many structures are being placed. Try again".to_owned());
        }
        let asked = order.clone();
        let next = start(move || Step::Area(area_of(&asked)))?;
        self.placements.ticket += 1;
        let ticket = self.placements.ticket;
        self.placements.waiting.push(Placing {
            ticket,
            by: by.clone(),
            order,
            next,
            arrived: None,
            reply: None,
        });
        self.held = Some(super::Held::Place(ticket));
        Ok(())
    }

    /// Runs the steps whose thread has answered. A replay runs them when the recording did.
    pub(crate) fn poll_placements(&mut self) {
        if self.commands.replaying {
            return;
        }
        let ready: Vec<u64> = self
            .placements
            .waiting
            .iter_mut()
            .filter_map(|p| {
                p.arrived = p.next.try_recv().ok();
                p.arrived.is_some().then_some(p.ticket)
            })
            .collect();
        for ticket in ready {
            self.note(|| Input::Placed { ticket });
            self.placing_step(ticket);
        }
    }

    /// Runs the next step of a placement, waiting for its thread if need be.
    pub(crate) fn placing_step(&mut self, ticket: u64) {
        let waiting = &mut self.placements.waiting;
        let Some(index) = waiting.iter().position(|p| p.ticket == ticket) else {
            return;
        };
        let mut placing = waiting.remove(index);
        let step = placing.arrived.take().or_else(|| placing.next.recv().ok());
        let done = match step {
            Some(Step::Area(area)) => match self.build_beside(&mut placing, area) {
                Ok(()) => {
                    self.placements.waiting.push(placing);
                    return;
                }
                Err(why) => Err(why),
            },
            Some(Step::Built(built)) => Ok(built),
            None => Err("The placement failed".to_owned()),
        };
        let Placing {
            by, order, reply, ..
        } = placing;
        self.answer_later(reply, |st| {
            let placed = done
                .and_then(|built| built)
                .and_then(|built| st.placed(&by, &order, built));
            if let Err(why) = placed {
                st.reply(&by, &why);
            }
        });
    }

    fn build_beside(
        &mut self,
        placing: &mut Placing,
        area: Result<Area, String>,
    ) -> Result<(), String> {
        let area = area?.ok_or(FAILED)?;
        let around = self.copy_of(&placing.by.world, area)?;
        let order = placing.order.clone();
        placing.next = start(move || {
            Step::Built(order.generator.place_copied(
                &order.world,
                &order.structure,
                order.at.into(),
                &around,
            ))
        })?;
        Ok(())
    }

    /// Puts what was built into the world and tells the sender.
    pub(super) fn placed(
        &mut self,
        by: &Source,
        order: &Order,
        built: Option<Built>,
    ) -> Result<(), String> {
        if !self.put_built(&by.world, built)? {
            return Err(FAILED.to_owned());
        }
        let said = format!(
            "Generated structure \"{}\" at {}",
            order.structure,
            super::place::at_text(order.at)
        );
        self.success(by, &said);
        Ok(())
    }
}

const FAILED: &str = "Failed to place structure";
