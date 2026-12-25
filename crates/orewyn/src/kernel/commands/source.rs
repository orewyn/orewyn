//! Who runs a command, and as whom and where: what `execute` changes.

use crate::kernel::combat::{cos, sin};
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::CONSOLE_LEVEL;

/// The level of the commands of a sign.
const SIGN_LEVEL: u8 = 2;

/// How much of what a command says is heard. Each hears less than the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Heard {
    All,
    /// Not why it failed: `execute` runs it for each of several.
    NoFailures,
    /// A sign runs it.
    Nothing,
}

/// Who runs a command, and from where.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    /// The player who sent it and hears the answer; `None` for standard input and RCON.
    pub player: Option<EntityId>,
    /// The operator level of the sender.
    pub level: u8,
    /// Whether the line came over RCON.
    pub rcon: bool,
    /// What `@s` means.
    pub executor: Option<EntityId>,
    /// The world it runs in.
    pub world: String,
    /// Where it runs, at the feet.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Whether local coordinates and `facing` start at the eyes.
    pub eyes: bool,
    /// How much of what it says is heard.
    pub heard: Heard,
}

/// The height of the eyes of a standing and of a sneaking player.
const EYES: (f64, f64) = (1.62, 1.27);

/// Two angles, wrapped to -180..180.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java keeps angles as floats"
)]
pub(super) fn wrap(degrees: f64) -> f32 {
    ((degrees + 180.0).rem_euclid(360.0) - 180.0) as f32
}

/// `^left ^up ^forwards` from a rotation, with vanilla's float sines.
fn local([yaw, pitch]: [f32; 2], [left, up, forwards]: [f64; 3]) -> [f64; 3] {
    let at = |d: f32| {
        // Vanilla's float constant for degrees to radians.
        let r = f64::from(d * 0.017_453_292_f32);
        (cos(r), sin(r))
    };
    let (yaw_cos, yaw_sin) = at(yaw + 90.0);
    let (pitch_cos, pitch_sin) = at(-pitch);
    let (up_cos, up_sin) = at(-pitch + 90.0);
    let ahead = [yaw_cos * pitch_cos, pitch_sin, yaw_sin * pitch_cos].map(f64::from);
    let above = [yaw_cos * up_cos, up_sin, yaw_sin * up_cos].map(f64::from);
    // The left of the two: -(ahead × above).
    let side = [
        above[1] * ahead[2] - above[2] * ahead[1],
        above[2] * ahead[0] - above[0] * ahead[2],
        above[0] * ahead[1] - above[1] * ahead[0],
    ];
    [0, 1, 2].map(|i| ahead[i] * forwards + above[i] * up + side[i] * left)
}

impl State {
    /// The source of a line that a player sends, or that the console does.
    pub(super) fn source(&self, player: Option<EntityId>) -> Source {
        let at = player
            .and_then(|p| self.parts.positions.get(&p).copied())
            .unwrap_or(Position::at((0.0, 0.0, 0.0)));
        let world = player
            .and_then(|p| self.members.get(&p).cloned())
            .unwrap_or_else(|| self.worlds.default_world().to_owned());
        Source {
            player,
            level: player.map_or(CONSOLE_LEVEL, |p| self.level_of(p)),
            rcon: false,
            executor: player,
            world,
            position: at.block(),
            rotation: [at.yaw, at.pitch],
            eyes: false,
            heard: Heard::All,
        }
    }

    /// The source of a command that a click on the sign at `pos` runs, as vanilla's
    /// `SignBlockEntity.createCommandSourceStack`: the player at the middle of the sign, as
    /// an operator of level 2, with nothing said.
    pub(super) fn sign_source(&self, player: EntityId, pos: [i32; 3]) -> Source {
        Source {
            level: SIGN_LEVEL,
            position: pos.map(|v| f64::from(v) + 0.5),
            rotation: [0.0, 0.0],
            heard: Heard::Nothing,
            ..self.source(Some(player))
        }
    }

    /// The height of the eyes of an entity above its feet.
    pub(super) fn eye_height(&self, entity: EntityId) -> f64 {
        if let Some(e) = self.entities.all.get(&entity) {
            // Vanilla's default: 85 % of the height.
            return super::selector::size(e.kind)[1] * 0.85;
        }
        let body = self.bodies.get(&entity);
        let sneaking = body.is_some_and(|b| b.stance.sneaking);
        if sneaking { EYES.1 } else { EYES.0 }
    }

    /// The point that local coordinates and `facing` start at.
    pub(super) fn anchor(&self, by: &Source) -> [f64; 3] {
        let [x, y, z] = by.position;
        let above = match by.executor {
            Some(e) if by.eyes => self.eye_height(e),
            _ => 0.0,
        };
        [x, y + above, z]
    }

    /// Three coordinates as seen from the source: numbers, `~` or `^` with offsets. With
    /// `center`, a whole number without `~` means the middle of that block across.
    pub(super) fn vec3(&self, by: &Source, text: &str, center: bool) -> Option<[f64; 3]> {
        let words: Vec<&str> = text.split(' ').collect();
        let [a, b, c] = <[&str; 3]>::try_from(words).ok()?;
        let number = |t: &str| {
            if t.is_empty() {
                Some(0.0)
            } else {
                t.parse::<f64>().ok()
            }
        };
        if let (Some(a), Some(b), Some(c)) = (
            a.strip_prefix('^'),
            b.strip_prefix('^'),
            c.strip_prefix('^'),
        ) {
            let from = self.anchor(by);
            let to = local(by.rotation, [number(a)?, number(b)?, number(c)?]);
            return Some([0, 1, 2].map(|i| from[i] + to[i]));
        }
        let mut out = [0.0; 3];
        for (i, word) in [a, b, c].into_iter().enumerate() {
            out[i] = match word.strip_prefix('~') {
                Some(offset) => by.position[i] + number(offset)?,
                None if center && i != 1 && !word.contains('.') => word.parse::<f64>().ok()? + 0.5,
                None => word.parse().ok()?,
            };
        }
        Some(out)
    }

    /// Yaw and pitch, each a number or `~` with an offset.
    pub(super) fn rotation(by: &Source, text: &str) -> Option<[f32; 2]> {
        let mut words = text.split(' ');
        let mut out = [0.0; 2];
        for (value, base) in out.iter_mut().zip(by.rotation) {
            let word = words.next()?;
            let angle = match word.strip_prefix('~') {
                Some("") => f64::from(base),
                Some(offset) => f64::from(base) + offset.parse::<f64>().ok()?,
                None => word.parse().ok()?,
            };
            *value = wrap(angle);
        }
        Some(out)
    }
}
