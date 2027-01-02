//! The value of each argument, and the parameter types that take them.

use alloc::string::String;
use alloc::vec::Vec;
pub use core::time::Duration;
pub use orewyn_shared::world::Range;

use crate::Rotation;
use crate::Uuid;
use crate::Vec3;
use crate::handles::PlayerHandle;

/// The value of one argument, as the instance sent it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Arg {
    /// A word, a choice or the rest of the line.
    Text(String),
    /// A whole number.
    Int(i32),
    /// `true` or `false`.
    Bool(bool),
    /// The players meant, at least one.
    Players(Vec<PlayerHandle>),
    /// A point.
    Position(Vec3),
    /// A number with a fraction.
    Decimal(f64),
    /// A time, in whole ticks.
    Duration(Duration),
    /// Yaw and pitch.
    Rotation(Rotation),
    /// Two coordinates, `x z`.
    Pair([f64; 2]),
    /// The two ends of a range.
    Range(Range),
    /// The entities meant, at least one.
    Entities(Vec<Entity>),
    /// One player, online or not.
    Profiles(Vec<Profile>),
    /// An optional argument that was left out.
    Absent,
    /// The names under which the scoreboard keeps the holders meant, at least one.
    Holders(Vec<String>),
}

/// An entity that a command names, as it was when the command ran.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// Its UUID.
    pub uuid: Uuid,
    /// Its type, such as `minecraft:zombie`.
    pub kind: String,
    /// Where it stood.
    pub position: Vec3,
    /// The ID of the world it was in.
    pub world: String,
    /// Where it looked.
    pub rotation: Rotation,
    /// Its handle, when it is a player.
    pub player: Option<PlayerHandle>,
}

/// A player that a command names, online or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Their UUID.
    pub uuid: Uuid,
    /// Their name.
    pub name: String,
    /// Their handle, when they are online.
    pub player: Option<PlayerHandle>,
}

/// What the pattern says an argument is. For the macro.
#[doc(hidden)]
pub mod kind {
    pub struct Str;
    pub struct Int;
    pub struct Bool;
    pub struct Player;
    pub struct Players;
    pub struct Position;
    pub struct Decimal;
    pub struct Duration;
    pub struct Entity;
    pub struct Entities;
    pub struct Profile;
    pub struct Holder;
    pub struct Holders;
    pub struct BlockPos;
    pub struct Rotation;
    pub struct Vec2;
    pub struct Column;
    pub struct Range;
    /// An argument that the sender can leave out.
    pub struct Optional<K>(K);
}

/// A parameter type that fits an argument of kind `K`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` does not fit this argument of the command pattern",
    note = "see the table in `orewyn::cmd`; an argument written `[name:kind]` takes an `Option`"
)]
pub trait FromArg<'a, K>: Sized {
    /// The value, if the argument is of the kind.
    fn from_arg(arg: &'a Arg) -> Option<Self>;
}

macro_rules! from_arg {
    ($kind:ident, $ty:ty, $pattern:pat => $value:expr) => {
        impl<'a> FromArg<'a, kind::$kind> for $ty {
            fn from_arg(arg: &'a Arg) -> Option<Self> {
                match arg {
                    $pattern => Some($value),
                    _ => None,
                }
            }
        }
    };
}

from_arg!(Str, &'a str, Arg::Text(t) => t);
from_arg!(Str, String, Arg::Text(t) => t.clone());
from_arg!(Int, i32, Arg::Int(i) => *i);
from_arg!(Int, i64, Arg::Int(i) => i64::from(*i));
from_arg!(Bool, bool, Arg::Bool(b) => *b);
from_arg!(Players, &'a [PlayerHandle], Arg::Players(p) => p);
from_arg!(Players, Vec<PlayerHandle>, Arg::Players(p) => p.clone());
from_arg!(Position, Vec3, Arg::Position(p) => *p);
from_arg!(Decimal, f64, Arg::Decimal(d) => *d);
from_arg!(Duration, Duration, Arg::Duration(d) => *d);
from_arg!(Entities, &'a [Entity], Arg::Entities(e) => e);
from_arg!(Entities, Vec<Entity>, Arg::Entities(e) => e.clone());
from_arg!(Holders, &'a [String], Arg::Holders(h) => h);
from_arg!(Holders, Vec<String>, Arg::Holders(h) => h.clone());
from_arg!(Profile, &'a [Profile], Arg::Profiles(p) => p);
from_arg!(Profile, Vec<Profile>, Arg::Profiles(p) => p.clone());
from_arg!(Rotation, Rotation, Arg::Rotation(r) => *r);
from_arg!(Vec2, [f64; 2], Arg::Pair(p) => *p);
from_arg!(Range, Range, Arg::Range(r) => *r);
from_arg!(BlockPos, crate::BlockPos, Arg::Position(p) => <[f64; 3]>::from(*p).map(whole).into());
from_arg!(Column, [i32; 2], Arg::Pair(p) => p.map(whole));

impl<'a> FromArg<'a, kind::Entity> for Entity {
    fn from_arg(arg: &'a Arg) -> Option<Self> {
        match arg {
            Arg::Entities(e) => e.first().cloned(),
            _ => None,
        }
    }
}

impl<'a> FromArg<'a, kind::Profile> for Profile {
    fn from_arg(arg: &'a Arg) -> Option<Self> {
        match arg {
            Arg::Profiles(p) => match p.as_slice() {
                [one] => Some(one.clone()),
                _ => None,
            },
            _ => None,
        }
    }
}

impl<'a> FromArg<'a, kind::Holder> for &'a str {
    fn from_arg(arg: &'a Arg) -> Option<Self> {
        match arg {
            Arg::Holders(h) => h.first().map(String::as_str),
            _ => None,
        }
    }
}

impl<'a> FromArg<'a, kind::Holder> for String {
    fn from_arg(arg: &'a Arg) -> Option<Self> {
        <&str as FromArg<'a, kind::Holder>>::from_arg(arg).map(String::from)
    }
}

impl<'a, K, T: FromArg<'a, K>> FromArg<'a, kind::Optional<K>> for Option<T> {
    fn from_arg(arg: &'a Arg) -> Option<Self> {
        match arg {
            Arg::Absent => Some(None),
            given => T::from_arg(given).map(Some),
        }
    }
}

impl<'a> FromArg<'a, kind::Player> for PlayerHandle {
    fn from_arg(arg: &'a Arg) -> Option<Self> {
        match arg {
            Arg::Players(p) => p.first().copied(),
            _ => None,
        }
    }
}

/// A whole number that the instance sent as a float.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the instance sends whole numbers within `i32`"
)]
fn whole(v: f64) -> i32 {
    v as i32
}

/// The argument at `at` as the type of the method's parameter. For the macro.
#[doc(hidden)]
pub fn __arg<'a, K, T: FromArg<'a, K>>(args: &'a [Arg], at: usize) -> Option<T> {
    args.get(at).and_then(T::from_arg)
}
