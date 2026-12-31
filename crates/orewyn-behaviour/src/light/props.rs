//! What the light engine needs to know about each block state.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::vanilla::light::grid::flag;

/// The six directions, in the order of the report: down, up, north, south, west, east. The
/// opposite of direction `d` is `d ^ 1`.
pub const DIRECTIONS: usize = 6;

/// A face occlusion shape: 16 by 16 cells, one bit each.
pub type Mask = [u64; 4];

const FULL: Mask = [u64::MAX; 4];
const EMPTY: Mask = [0; 4];

/// The light properties of one block state, as the vanilla engine reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StateLight {
    /// The light the state gives (0 to 15).
    pub emission: u8,
    /// How much light it takes away (0 to 15).
    pub dampening: u8,
    /// Whether the block is air (`air`, `cave_air` or `void_air`). Vanilla skips chunk sections
    /// that hold only air when it looks for the lowest sky light source of a column.
    pub air: bool,
    /// The occlusion shape of each face. All empty for a state whose shape does not count (as
    /// vanilla decides it).
    pub faces: [Mask; DIRECTIONS],
}

impl StateLight {
    /// A state with a level of emission and dampening and no face shapes.
    #[must_use]
    pub fn plain(emission: u8, dampening: u8) -> Self {
        Self {
            emission,
            dampening,
            air: false,
            faces: [EMPTY; DIRECTIONS],
        }
    }

    /// A state with the same face shape on every side.
    #[must_use]
    pub fn with_faces(emission: u8, dampening: u8, faces: [Mask; DIRECTIONS]) -> Self {
        Self {
            emission,
            dampening,
            air: false,
            faces,
        }
    }

    /// The same state, marked as air.
    #[must_use]
    // test surface: tests build a table of states by hand.
    pub fn as_air(mut self) -> Self {
        self.air = true;
        self
    }

    /// The mask of a completely covered face.
    #[must_use]
    // test surface: tests build a table of states by hand.
    pub fn full_face() -> Mask {
        FULL
    }

    /// What it costs a light level to enter this state: at least 1.
    #[must_use]
    pub fn cost(&self) -> u8 {
        self.dampening.max(1)
    }

    /// Whether the faces of two states, meeting in direction `dir` of `self`, leave no gap.
    #[must_use]
    pub fn occludes(&self, to: &Self, dir: usize) -> bool {
        let a = &self.faces[dir];
        let b = &to.faces[dir ^ 1];
        (0..4).all(|i| a[i] | b[i] == u64::MAX)
    }
}

/// The light properties of every block state, by state ID, stored as a short list of distinct
/// classes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightProps {
    classes: Vec<StateLight>,
    class_of_state: Vec<u16>,
    /// The [`flag`] bits of each class.
    flags: Vec<u8>,
    air: u16,
}

impl LightProps {
    /// Builds the table from one entry per state ID. State 0 must be air.
    ///
    /// # Errors
    ///
    /// Fails if there are more than 65,000 distinct classes or no states.
    // test surface: tests build a table of states by hand.
    pub fn from_states(states: &[StateLight]) -> Result<Self, String> {
        Self::collect(states.iter().map(|s| Ok(*s)))
    }

    /// Sorts the states into classes as they come, so the table of every state is never held.
    fn collect(states: impl Iterator<Item = Result<StateLight, String>>) -> Result<Self, String> {
        let mut ids: BTreeMap<StateLight, u16> = BTreeMap::new();
        let mut classes = Vec::new();
        let mut class_of_state = Vec::with_capacity(states.size_hint().0);
        for s in states {
            let s = s?;
            let next = u16::try_from(classes.len()).map_err(|_| "too many light classes")?;
            let id = *ids.entry(s).or_insert_with(|| {
                classes.push(s);
                next
            });
            class_of_state.push(id);
        }
        let air = *class_of_state.first().ok_or("no states")?;
        let flags = classes.iter().map(flags_of).collect();
        Ok(Self {
            classes,
            class_of_state,
            flags,
            air,
        })
    }

    /// Reads `reports/light.json`, which `cargo xtask extract-data` writes.
    ///
    /// The rows go from the text into fixed arrays and from there into classes: as a tree of
    /// JSON values the report took 48 MB to read
    /// ([ADR-0186](../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
    ///
    /// # Errors
    ///
    /// Fails if the JSON has another shape.
    pub fn from_report(json: &str) -> Result<Self, String> {
        let report: Report = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let masks: Vec<Mask> = report
            .masks
            .iter()
            .map(|m| parse_mask(m))
            .collect::<Result<_, _>>()?;
        Self::collect(report.states.iter().map(|row| state_of(row, &masks)))
    }

    /// The class of a block state; unknown states count as air.
    #[must_use]
    pub fn class(&self, state: u32) -> u16 {
        self.class_of_state
            .get(state as usize)
            .copied()
            .unwrap_or(self.air)
    }

    /// The properties of a class.
    #[must_use]
    pub fn get(&self, class: u16) -> &StateLight {
        &self.classes[class as usize]
    }

    /// The [`flag`] bits of a class.
    pub(crate) fn flags(&self, class: u16) -> u8 {
        self.flags[usize::from(class)]
    }

    /// The class of air.
    #[must_use]
    pub fn air(&self) -> u16 {
        self.air
    }
}

/// `light.json`: the distinct face shapes, and one row for each state ID: emission, dampening,
/// flags (1: the faces count, 2: air) and the index of the shape of each of the six faces.
#[derive(Deserialize)]
struct Report {
    masks: Vec<String>,
    states: Vec<[u16; 3 + DIRECTIONS]>,
}

fn state_of(row: &[u16; 3 + DIRECTIONS], masks: &[Mask]) -> Result<StateLight, String> {
    let [emission, dampening, flags, shapes @ ..] = *row;
    let mut faces = [EMPTY; DIRECTIONS];
    if flags & 1 == 1 {
        for (face, shape) in faces.iter_mut().zip(shapes) {
            *face = *masks.get(usize::from(shape)).ok_or("bad mask")?;
        }
    }
    Ok(StateLight {
        emission: u8::try_from(emission).map_err(|_| "bad emission")?,
        dampening: u8::try_from(dampening).map_err(|_| "bad dampening")?,
        air: flags & 2 == 2,
        faces,
    })
}

fn flags_of(s: &StateLight) -> u8 {
    let shaped = s.faces.iter().any(|f| *f != EMPTY);
    let enters = s.cost() < 15;
    let plain = s.cost() == 1 && !shaped;
    let mut out = 0;
    for (bit, on) in [
        (flag::PLAIN, plain),
        (flag::ODD, enters && !plain),
        (flag::SHAPED, shaped),
        (flag::CLEAR, s.dampening == 0),
    ] {
        out |= if on { bit } else { 0 };
    }
    out
}

fn parse_mask(hex: &str) -> Result<Mask, String> {
    if hex.len() != 64 {
        return Err(format!("mask `{hex}` is not 64 hex digits"));
    }
    let mut mask = EMPTY;
    for (i, word) in mask.iter_mut().enumerate() {
        let part = &hex[(3 - i) * 16..(4 - i) * 16];
        *word = u64::from_str_radix(part, 16).map_err(|e| e.to_string())?;
    }
    Ok(mask)
}
