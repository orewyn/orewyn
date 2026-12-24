//! Note blocks, bells, copper bulbs and trapped chests.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Face, HEADS, Kind, Prop};
use crate::vanilla::redstone::{Direction, Flags, Host, Noise, Redstone, offset};

/// The highest hit on a bell's side that still rings it.
const BELL_TOP: f32 = 0.8124;
/// The block event that rings a bell.
const RING: u8 = 1;
/// How many notes a note block has.
const NOTES: u8 = 25;

impl Redstone {
    /// The note block `state` with the instrument of the head above it, or else of the block
    /// below.
    pub(crate) fn with_instrument_at<H: Host>(&self, h: &H, pos: BlockPos, state: u32) -> u32 {
        let of = |dir| h.instrument(h.state(offset(pos, dir)));
        let above = of(Direction::Up);
        let instrument = if above >= HEADS {
            above
        } else {
            // A head below is no instrument.
            let below = of(Direction::Down);
            if below >= HEADS { 0 } else { below }
        };
        self.table.with_instrument(state, instrument)
    }

    /// Queues the note, which a block right above the note block mutes unless it is a head
    /// that gives the instrument.
    fn play_note<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let i = self.table.info(h.state(pos));
        let above = h.state(offset(pos, Direction::Up));
        if i.instrument >= HEADS || self.table.info(above).kind == Kind::Air {
            h.block_event(pos, i.block, 0, 0);
        }
    }

    pub(crate) fn note_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let powered = self.has_neighbor_signal(h, pos);
        if powered == self.table.info(state).powered {
            return;
        }
        if powered {
            self.play_note(h, pos);
        }
        let new = self.table.with_bool(state, Prop::Powered, powered);
        h.set_state(pos, new, Flags::ALL);
    }

    /// A player raises the note, which plays it.
    pub(crate) fn tune<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        let note = (self.table.info(state).note + 1) % NOTES;
        h.set_state(pos, self.table.with_note(state, note), Flags::ALL);
        self.play_note(h, pos);
        true
    }

    /// A player hits the block at `pos` (`attack`), which plays a note block and lights
    /// redstone ore.
    pub fn attack<H: Host>(&self, h: &mut H, pos: BlockPos) {
        match self.table.info(h.state(pos)).kind {
            Kind::NoteBlock => self.play_note(h, pos),
            Kind::RedstoneOre => self.light_ore(h, pos),
            _ => {}
        }
    }

    /// The sound of a queued note or ring. False if the block is no longer the one that
    /// queued it.
    pub(crate) fn signal_event<H: Host>(&self, h: &mut H, pos: BlockPos, id: u8) -> bool {
        let i = self.table.info(h.state(pos));
        let noise = match i.kind {
            Kind::NoteBlock => Noise::Note {
                instrument: i.instrument,
                note: i.note,
            },
            Kind::Bell => return id == RING,
            _ => return false,
        };
        h.noise(pos, noise);
        true
    }

    /// Rings the bell at `pos`, swinging towards `dir`.
    fn ring<H: Host>(&self, h: &mut H, pos: BlockPos, dir: Direction) {
        let block = self.table.info(h.state(pos)).block;
        h.block_event(pos, block, RING, dir as u8);
        h.noise(pos, Noise::Bell);
    }

    /// A gust works levers, buttons, bells, doors, trapdoors and gates (`onExplosionHit`).
    pub fn blown<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        let i = self.table.info(state);
        match i.kind {
            Kind::Lever => {
                self.pull_lever(h, pos, state);
            }
            Kind::Button { .. } => {
                self.press_button(h, pos, state);
            }
            Kind::Bell => self.ring(h, pos, i.facing),
            _ => self.blow_open(h, pos, state),
        }
    }

    /// Whether the state is a bell.
    pub(crate) fn is_bell(&self, state: u32) -> bool {
        self.table.info(state).kind == Kind::Bell
    }

    /// Whether the state is a note block.
    pub(crate) fn is_note_block(&self, state: u32) -> bool {
        self.table.info(state).kind == Kind::NoteBlock
    }

    /// A player clicks `face` of the bell at `pos`, `height` above its lowest corner. Only
    /// the sides that the bell swings to ring it.
    pub fn hit_bell<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        face: Direction,
        height: f32,
    ) -> bool {
        let i = self.table.info(h.state(pos));
        let vertical = matches!(face, Direction::Down | Direction::Up);
        if i.kind != Kind::Bell || vertical || height > BELL_TOP {
            return false;
        }
        let proper = match i.face {
            Face::Floor => i.facing.same_axis(face),
            Face::Wall => !i.facing.same_axis(face),
            Face::Ceiling => true,
        };
        if proper {
            self.ring(h, pos, face);
        }
        proper
    }

    pub(crate) fn bell_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let powered = self.has_neighbor_signal(h, pos);
        if powered == i.powered {
            return;
        }
        if powered {
            self.ring(h, pos, i.facing);
        }
        let new = self.table.with_bool(state, Prop::Powered, powered);
        h.set_state(pos, new, Flags::ALL);
    }

    /// A copper bulb turns over on each new signal and keeps what it shows.
    pub(crate) fn bulb_check<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let powered = self.has_neighbor_signal(h, pos);
        if powered == i.powered {
            return;
        }
        let mut new = self.table.with_bool(state, Prop::Powered, powered);
        if powered {
            new = self.table.with_bool(new, Prop::Lit, !i.lit);
            h.noise(pos, Noise::Bulb { lit: !i.lit });
        }
        h.set_state(pos, new, Flags::ALL);
    }

    /// The number of players at a trapped chest changed.
    pub fn openers_changed<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let i = self.table.info(h.state(pos));
        if i.kind == Kind::TrappedChest {
            h.update_neighbors(pos, i.block);
            h.update_neighbors(offset(pos, Direction::Down), i.block);
        }
    }
}
