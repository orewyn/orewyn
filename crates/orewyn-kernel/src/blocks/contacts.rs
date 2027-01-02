//! Which entities reach into the blocks that entities matter to, such as pressure plates and
//! tripwires. The blocks hear of them after the entities moved; the block ticks look again before
//! they run, as vanilla's ask where entities are then.
//!
//! The look after the entities moved also tells the blocks that one passed through
//! ([`super::sweeps`]).
//!
//! `ponytail:` players, mobs, item entities, experience orbs, minecarts, falling blocks and arrows
//! only. Upgrade path: the boxes of the other entities.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::sweeps::note_passed;
use super::toucher::Toucher;
use super::touchers::{Of, cart_toucher, signalled};
use super::write::Editor;
use crate::kernel::acts::Acts;
use crate::kernel::acts::STEP;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::minecart::Cart;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::model::item::ItemData;
use orewyn_contracts::BlockHook;

/// What vanilla shrinks a box by before it looks for the blocks in it.
const DEFLATE: f64 = 1.0e-5;

/// The blocks that a box reaches into.
pub(crate) fn blocks_in(min: [f64; 3], max: [f64; 3]) -> impl Iterator<Item = Pos> + use<> {
    let [x0, y0, z0] = block_of(min.map(|v| v + DEFLATE));
    let [x1, y1, z1] = block_of(max.map(|v| v - DEFLATE));
    (x0..=x1).flat_map(move |x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| [x, y, z])))
}

/// The blocks that the boxes are in and that ask about them, each with the number of its box,
/// in the order of the boxes and of the blocks of each.
fn asking(editor: &Editor<'_>, boxes: &[(Toucher, Of)]) -> Vec<(usize, Pos, u32)> {
    // Boxes are small and entities stand together, so most blocks are in the chunk section of
    // the one before, and most have its state, such as air.
    let near = editor.chunks.near();
    let mut last = None;
    let mut found = Vec::new();
    for (number, (t, _)) in boxes.iter().enumerate() {
        for pos in blocks_in(t.min, t.max) {
            let Some(state) = near.state(pos) else {
                continue;
            };
            let asks = match last {
                Some((seen, asks)) if seen == state => asks,
                _ => editor.touches(state),
            };
            last = Some((state, asks));
            if asks {
                found.push((number, pos, state));
            }
        }
    }
    found
}

/// Notes each box in the blocks that ask about it.
fn note(
    editor: &mut Editor<'_>,
    acts: &mut Acts,
    items: &ItemData,
    mut boxes: Vec<(Toucher, Of)>,
    watched: bool,
) {
    let found = asking(editor, &boxes);
    // The cart whose slots have been read for its signal.
    let mut read = None;
    for (number, pos, state) in found {
        let Some((t, of)) = boxes.get_mut(number) else {
            continue;
        };
        let registry = editor.chunks.registry();
        let block = registry.and_then(|r| r.block_name(state));
        let presses = match (&*of, block) {
            (Of::Player(p), Some(block)) if watched => acts.presses(*p, pos, block, t),
            _ => true,
        };
        if presses {
            if let Of::Cart(cart) = *of
                && read != Some(cart)
                && let Some(found) = editor.chunks.carts.get(cart)
            {
                read = Some(cart);
                *t = signalled(*t, found, Some(items));
            }
            editor.chunks.live.touching.entry(pos).or_default().push(*t);
        }
    }
}

impl Editor<'_> {
    /// Tells each block that an entity is in, in the order of their positions.
    pub(crate) fn entities_inside(&mut self) {
        let live = &self.chunks.live;
        let touched: BTreeSet<Pos> = live
            .touching
            .keys()
            .chain(live.passed.keys())
            .copied()
            .collect();
        for pos in touched {
            if let Some(state) = self.chunks.state(pos) {
                let claimed = &mut self.chunks.ticks.claimed;
                if claimed.note(state, BlockHook::EntityContact, pos, None) {
                    continue;
                }
                self.live(state, |live, level| live.entity_inside(level, pos));
            }
        }
    }

    /// Notes the minecarts and `arrows` where they are now, in place of where they were. For
    /// a host with no players, which does not run `find_touching`.
    pub(crate) fn touch_moved(&mut self, arrows: impl Iterator<Item = Toucher>) {
        for list in self.chunks.live.touching.values_mut() {
            list.retain(|t| !t.minecart && !t.arrow);
        }
        self.chunks.live.touching.retain(|_, list| !list.is_empty());
        let carts = self.chunks.carts.iter();
        let items = self.chunks.live.items.as_deref();
        let moved: Vec<(Toucher, Option<&Cart>)> = carts
            .map(|(_, c)| (cart_toucher(c), Some(c)))
            .chain(arrows.map(|t| (t, None)))
            .collect();
        let mut found = Vec::new();
        for (t, cart) in moved {
            let asks = |pos: &Pos| self.chunks.state(*pos).is_some_and(|s| self.touches(s));
            let at: Vec<Pos> = blocks_in(t.min, t.max).filter(asks).collect();
            if !at.is_empty() {
                let t = cart.map_or(t, |c| signalled(t, c, items));
                found.extend(at.into_iter().map(|pos| (pos, t)));
            }
        }
        for (pos, t) in found {
            self.chunks.live.touching.entry(pos).or_default().push(t);
        }
    }

    pub(super) fn touches(&self, state: u32) -> bool {
        let live = self.chunks.behaviour(state).and_then(|p| p.live());
        let claimed = &self.chunks.ticks.claimed;
        claimed.owner(state, BlockHook::EntityContact).is_some()
            || live.is_some_and(|l| l.touches(state))
    }
}

/// Whether a block of the world can act on what is in it.
fn acts(chunks: &WorldChunks) -> bool {
    let mut providers = chunks.providers.blocks.iter();
    !chunks.ticks.claimed.active.is_empty() || providers.any(|p| p.live().is_some())
}

impl State {
    /// Notes which entities are in the blocks that they matter to, for the block ticks that
    /// ask.
    ///
    /// `ponytail:` on the tick thread: a world's boxes are too few to share, and gathering
    /// them is most of the step. Upgrade path: the boxes of all worlds in one batch.
    pub(crate) fn find_touching(&mut self) {
        self.find_in_blocks(false);
    }

    /// [`Self::find_touching`]; with `sweep`, also notes what passed through blocks since the
    /// last sweep.
    fn find_in_blocks(&mut self, sweep: bool) {
        let watched = self.watched(STEP);
        let mut found = self.touchers_of_acting_worlds();
        let mut seats = self.cat_seats();
        for (world, chunks) in &mut self.chunks {
            chunks.live.touching.clear();
            chunks.live.passed.clear();
            chunks.live.cat_seats = seats.remove(world).unwrap_or_default();
            if !acts(chunks) {
                chunks.live.swept.clear();
                continue;
            }
            let changed = self.blocks.changed.entry(world.clone()).or_default();
            let mut editor = Editor::new(chunks, changed);
            let data = &self.inventories.data;
            let boxes = found.remove(world).unwrap_or_default();
            if sweep {
                let last = std::mem::take(&mut editor.chunks.live.swept);
                editor.chunks.live.swept =
                    note_passed(&mut editor, &boxes, &self.moves, &last, watched);
            }
            note(&mut editor, &mut self.acts, data, boxes, watched);
        }
        self.acts.stepped_off();
        if sweep {
            self.moves.swept();
        }
    }

    /// The boxes that can touch a block, by world. None when no block of any world acts:
    /// finding them costs a look at every player.
    fn touchers_of_acting_worlds(&mut self) -> BTreeMap<String, Vec<(Toucher, Of)>> {
        if !self.chunks.values().any(acts) {
            return BTreeMap::new();
        }
        let entities = self.footprint_entities();
        let found = self.touchers(&entities).into_iter();
        found.map(|(world, t)| (world.to_owned(), t)).collect()
    }

    /// Finds the entities where they are now and tells the blocks that they are in.
    pub(crate) fn tick_contacts(&mut self) {
        self.find_steps();
        self.find_in_blocks(true);
        for (world, chunks) in &mut self.chunks {
            if !chunks.live.touching.is_empty() || !chunks.live.passed.is_empty() {
                let changed = self.blocks.changed.entry(world.clone()).or_default();
                Editor::new(chunks, changed).entities_inside();
            }
        }
    }
}
