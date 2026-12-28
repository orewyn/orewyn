//! A family of blocks: what placing, a neighbour change and support mean for it. Every family is
//! one module under `families/`; the Java class of a block picks it.

use crate::vanilla::worldgen::features::{State, can_survive, flag};
use orewyn_shared::world::behaviour::{Placement, Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::families;
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

/// A placement being worked out.
pub(crate) struct Place<'a> {
    pub w: World<'a>,
    /// The blocks that the item places: the standing block, then its wall form.
    pub blocks: &'a [String],
    /// Where the block goes.
    pub pos: Pos,
    /// The clicked side of the clicked block.
    pub face: Side,
    /// Whether the clicked block is the one that the new block takes the place of.
    pub replacing_clicked: bool,
    /// Where the player clicked, from the lowest corner of `pos`.
    pub at: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub sneaking: bool,
}

impl Place<'_> {
    /// The horizontal side the player faces.
    pub fn look(&self) -> Side {
        look::horizontal(self.yaw)
    }

    /// The sides ordered by the look, the clicked block first when it is not replaced.
    pub fn nearest(&self) -> Vec<Side> {
        let mut order = look::nearest(self.yaw, self.pitch).to_vec();
        if !self.replacing_clicked {
            let toward = self.face.opposite();
            order.retain(|s| *s != toward);
            order.insert(0, toward);
        }
        order
    }

    /// Whether the click was on the upper half of the block space.
    pub fn upper_half(&self) -> bool {
        self.face == Side::Down || (self.face != Side::Up && self.at[1] > 0.5)
    }

    /// The state at the place.
    pub fn there(&self) -> State {
        self.w.get(self.pos)
    }

    /// The default state of a block, waterlogged if it can be and goes into a water source.
    pub fn state_of(&self, block: &str, pos: Pos) -> Option<State> {
        let state = self.w.data.states.default_state(block)?;
        let wet = self.w.water_source(pos);
        Some(self.w.with_bool(state, "waterlogged", wet))
    }

    /// The standing block of the item, in this place.
    pub fn block(&self) -> Option<State> {
        self.state_of(self.blocks.first()?, self.pos)
    }

    /// The standing block of the item with one property set, in this place.
    pub fn block_with(&self, key: &str, value: &str) -> Option<Vec<(Pos, State)>> {
        Some(vec![(self.pos, self.w.with(self.block()?, key, value))])
    }

    /// The standing block of the item, turned to `side`.
    pub fn facing(&self, side: Side) -> Option<Vec<(Pos, State)>> {
        self.block_with("facing", look::name(side))
    }

    /// The first of `states` that `rules` let stay in this place.
    pub fn first_standing(
        &self,
        rules: &dyn Family,
        states: impl IntoIterator<Item = State>,
    ) -> Option<Vec<(Pos, State)>> {
        let mut states = states.into_iter();
        let state = states.find(|&s| rules.survives(&self.w, self.pos, s))?;
        Some(vec![(self.pos, state)])
    }

    /// Whether `there` is the block of the item.
    pub fn is_own(&self, there: State) -> bool {
        self.blocks.first().is_some_and(|b| b == self.w.name(there))
    }

    /// Whether a block can take the place of the one at `pos`.
    pub fn free(&self, pos: Pos) -> bool {
        let state = self.w.view.state(pos);
        state.is_some_and(|s| self.w.flag(s, flag::REPLACEABLE))
    }
}

/// The rules of a family. The defaults are those of a plain block.
pub(crate) trait Family: Sync {
    /// The states to set for `cx`, the clicked block first; `None` to refuse.
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        Some(vec![(cx.pos, cx.block()?)])
    }

    /// Whether the item of another block takes the place of the block at `cx.pos`, though the
    /// state is not replaceable.
    fn gives_way(&self, _cx: &Place<'_>, _there: State) -> bool {
        false
    }

    /// Whether the item adds to the block `there`, such as a second slab or candle.
    fn merges(&self, _cx: &Place<'_>, _there: State, _clicked: bool) -> bool {
        false
    }

    /// The state after the neighbour on `side` changed to `neighbour`.
    fn update(
        &self,
        _w: &World<'_>,
        _pos: Pos,
        state: State,
        _side: Side,
        _neighbour: State,
    ) -> State {
        state
    }

    /// The state after a player who looks along `yaw` clicks the block; `None` when a click
    /// does nothing.
    fn clicked(&self, _w: &World<'_>, _state: State, _yaw: f32) -> Option<State> {
        None
    }

    /// Whether a neighbour change breaks the block when it cannot stay. Vanilla asks some
    /// blocks only when they are placed.
    fn breaks_unsupported(&self) -> bool {
        true
    }

    /// Whether the block can stay where it is.
    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        can_survive(w, state, pos)
    }

    /// The scheduled tick that the block wants once it is set or a neighbour changed.
    fn tick_after_update(
        &self,
        _w: &World<'_>,
        _pos: Pos,
        _state: State,
    ) -> Option<(u32, TickPriority)> {
        None
    }

    /// Whether random ticks reach the block.
    fn ticks_randomly(&self) -> bool {
        false
    }

    /// A random tick.
    fn random_tick(
        &self,
        _w: &World<'_>,
        _pos: Pos,
        _state: State,
        _random: &mut TickRandom,
    ) -> Reaction {
        Reaction::default()
    }

    /// Its scheduled tick is due.
    fn scheduled_tick(
        &self,
        _w: &World<'_>,
        _pos: Pos,
        _state: State,
        _random: &mut TickRandom,
    ) -> Reaction {
        Reaction::default()
    }
}

/// The family of the block of a state.
pub(crate) fn family(w: &World<'_>, state: State) -> &'static dyn Family {
    w.data
        .families
        .of(state)
        .map_or(&families::Plain, |(_, family)| family)
}

/// What an item that places `blocks` does.
pub(crate) fn place(w: World<'_>, blocks: &[String], p: &Placement<'_>) -> Option<Vec<(Pos, u32)>> {
    let block = w.data.states.default_state(blocks.first()?)?;
    let rules = family(&w, block);
    let mut cx = Place {
        w,
        blocks,
        pos: p.against,
        face: p.face,
        replacing_clicked: true,
        at: p.cursor,
        yaw: p.yaw,
        pitch: p.pitch,
        sneaking: p.sneaking,
    };
    let clicked = w.view.state(p.against)?;
    let merge = rules.merges(&cx, clicked, true);
    let replaces =
        w.flag(clicked, flag::REPLACEABLE) || family(&w, clicked).gives_way(&cx, clicked);
    if !merge && (!replaces || w.same_block(clicked, block)) {
        cx.pos = p.face.from(p.against);
        cx.replacing_clicked = false;
        let step = |i: usize| {
            f32::from(i8::from(cx.pos[i] > p.against[i]))
                - f32::from(i8::from(cx.pos[i] < p.against[i]))
        };
        cx.at = [
            p.cursor[0] - step(0),
            p.cursor[1] - step(1),
            p.cursor[2] - step(2),
        ];
    }
    let there = w.view.state(cx.pos)?;
    let free = cx.free(cx.pos) || family(&w, there).gives_way(&cx, there);
    if !free && !rules.merges(&cx, there, cx.replacing_clicked) {
        return None;
    }
    let states = rules.place(&cx)?;
    let stands = states
        .iter()
        .all(|(pos, s)| family(&w, *s).survives(&w, *pos, *s));
    stands.then_some(states)
}
