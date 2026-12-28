//! A body that moves by itself from tick to tick: what the client of a player
//! keeps between two moves.

/// The keys that steer a player in one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(clippy::struct_excessive_bools, reason = "independent keys")]
pub struct Keys {
    /// Walk ahead.
    pub forward: bool,
    /// Walk back.
    pub back: bool,
    /// Walk to the left.
    pub left: bool,
    /// Walk to the right.
    pub right: bool,
    /// Jump, swim up, or rise in flight.
    pub jump: bool,
    /// Sneak, swim down, or sink in flight.
    pub sneak: bool,
    /// Sprint.
    pub sprint: bool,
    /// Use the item in the hand, which slows the player.
    pub use_item: bool,
}

/// What a fish whose eyes are under water adds upwards in each tick.
pub const BUOYANCY: f32 = 0.005;

/// What steers a living entity that is no player: what vanilla's AI sets before a tick
/// (`xxa`, `zza`, `speed` and `jumping`). It holds until it is changed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Drive {
    /// The input to the left.
    pub side: f32,
    /// The input ahead.
    pub ahead: f32,
    /// The walking speed: the movement speed attribute, times what the AI asks.
    pub speed: f32,
    /// Jump, or swim up.
    pub jump: bool,
    /// Its AI can float, as in vanilla: in a fluid a jump swims up softly. A mob that cannot leaps
    /// up.
    pub floats: bool,
    /// The vertical input of a mob that flies (`yya`): no gravity pulls it, so 0 hovers.
    /// For a fish, what it adds to its speed upwards while in water. `None` for a mob that
    /// gravity pulls. A type that neither flies nor swims ignores it.
    pub flight: Option<f32>,
}

impl Drive {
    /// Stays where it is in the air, as a flier with no path does.
    pub const HOVER: Self = Self {
        side: 0.0,
        ahead: 0.0,
        speed: 0.0,
        jump: false,
        floats: true,
        flight: Some(0.0),
    };

    /// Stays where it is under water, as a fish with no path does: it holds itself up
    /// against its own sinking.
    pub const AFLOAT: Self = Self {
        flight: Some(BUOYANCY),
        ..Self::HOVER
    };

    /// The same inputs for a mob that flies: up (`climb` 1), down (-1) or level (0) at its speed,
    /// as vanilla does. A flier never jumps.
    #[must_use]
    pub fn flying(self, climb: f32) -> Self {
        Self {
            jump: false,
            flight: Some(climb * self.speed),
            ..self
        }
    }
}

/// How a body holds itself. It decides how tall it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pose {
    /// Upright.
    #[default]
    Standing,
    /// Crouched.
    Crouching,
    /// Flat: swimming, crawling or gliding.
    Flat,
}

/// The size of a body in each pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Build {
    /// The width in every pose.
    pub width: f32,
    /// The height standing, crouching and flat.
    pub heights: [f32; 3],
    /// The height of the eyes standing, crouching and flat.
    pub eyes: [f32; 3],
    /// The highest step it walks up.
    pub step: f32,
    /// The speed that a jump starts with: the jump strength attribute.
    pub jump: f32,
}

impl Build {
    /// A vanilla player.
    pub const PLAYER: Self = Self {
        width: 0.6,
        heights: [1.8, 1.5, 0.6],
        eyes: [1.62, 1.27, 0.4],
        step: 0.6,
        jump: 0.42,
    };
}

/// The status effects that change how a body moves. A level is the amplifier plus one,
/// and 0 when the effect is not active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MoveEffects {
    /// Speed.
    pub speed: u16,
    /// Slowness.
    pub slowness: u16,
    /// Jump boost.
    pub jump_boost: u16,
    /// Levitation.
    pub levitation: u16,
    /// Slow falling.
    pub slow_falling: bool,
    /// Dolphin's grace.
    pub dolphins_grace: bool,
    /// Weaving, which eases cobwebs.
    pub weaving: bool,
}

/// A moving body and all that one tick leaves to the next.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the independent states of a vanilla entity"
)]
pub struct Mover {
    /// The size.
    pub build: Build,
    /// Where the feet are.
    pub pos: [f64; 3],
    /// The speed in blocks per tick.
    pub velocity: [f64; 3],
    /// The yaw in degrees.
    pub yaw: f32,
    /// The pitch in degrees.
    pub pitch: f32,
    /// It wears a glider.
    pub glider: bool,
    /// It flies, as in creative mode.
    pub flying: bool,
    /// The last move ended on the ground.
    pub on_ground: bool,
    /// The last move ran into a wall.
    pub wall: bool,
    /// The wall was only grazed, which does not end a sprint.
    pub grazed: bool,
    /// It sprints.
    pub sprinting: bool,
    /// It swims.
    pub swimming: bool,
    /// It glides.
    pub gliding: bool,
    /// It crouches, decided at the start of the tick.
    pub crouching: bool,
    /// How it holds itself.
    pub pose: Pose,
    /// The keys of the last tick.
    pub keys: Keys,
    /// What steers it when it is no player.
    pub drive: Option<Drive>,
    /// Gravity is off for it, as vanilla's `NoGravity`.
    pub no_gravity: bool,
    /// For a mob that flies, its vertical input (`yya`): no gravity pulls it. For a
    /// swimmer, what it adds to its speed upwards while in water.
    pub flight: Option<f32>,
    /// It moves in water as vanilla's fish do, and falls like anything else out of it.
    pub swims: bool,
    /// It keeps the velocity that its mind gives it in water, as vanilla's squids do, and
    /// sinks out of it.
    pub drifts: bool,
    /// Lava holds it up and it walks on it as on land, as vanilla's striders do.
    pub strides: bool,
    /// The ticks until it can jump again.
    pub jump_delay: u8,
    /// How far it has fallen.
    pub fall: f64,
    /// What a cobweb or a bush leaves of the next move.
    pub stuck: Option<[f64; 3]>,
    /// The block it stands on.
    pub support: Option<[i32; 3]>,
    /// It stood on nothing at the last look.
    pub unsupported: bool,
    /// How many ticks of freezing powder snow has added up.
    pub frozen: u32,
    /// What freezing takes from the walking speed.
    pub chill: f32,
    /// It was in powder snow in this tick.
    pub in_powder_snow: bool,
    /// The status effects on it.
    pub effects: MoveEffects,
}

impl Mover {
    /// A body at rest.
    #[must_use]
    pub fn at(build: Build, pos: [f64; 3]) -> Self {
        Self {
            build,
            pos,
            velocity: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            glider: false,
            flying: false,
            on_ground: false,
            wall: false,
            grazed: false,
            sprinting: false,
            swimming: false,
            gliding: false,
            crouching: false,
            pose: Pose::Standing,
            keys: Keys::default(),
            drive: None,
            no_gravity: false,
            flight: None,
            swims: false,
            drifts: false,
            strides: false,
            jump_delay: 0,
            fall: 0.0,
            stuck: None,
            support: None,
            unsupported: false,
            frozen: 0,
            chill: 0.0,
            in_powder_snow: false,
            effects: MoveEffects::default(),
        }
    }
}
