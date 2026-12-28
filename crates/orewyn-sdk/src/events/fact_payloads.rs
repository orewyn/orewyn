//! Reading the payloads of [`super::facts`].

use super::facts::{
    Fact, Killer, PlayerBroke, PlayerCrafted, PlayerDied, PlayerDropped, PlayerFell, PlayerHit,
    PlayerHurt, PlayerInteracted, PlayerMined, PlayerPickedUp, PlayerQuit, PlayerUsed,
};
use super::progress::{player, text};
use super::{Event, Raised};
use alloc::string::String;

/// Reads the count and the item of a payload.
fn counted(rest: &[u8]) -> Option<(u32, String)> {
    let (count, item) = rest.split_first_chunk::<4>()?;
    Some((u32::from_le_bytes(*count), text(item)?))
}

fn killer(rest: &[u8]) -> Option<Killer> {
    match rest.split_first()? {
        (0, _) => Some(Killer::None),
        (1, mob) => Some(Killer::Mob(text(mob)?)),
        (_, handle) => Some(Killer::Player(player(handle)?.0)),
    }
}

impl PlayerUsed {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let item = text(rest)?;
        Some(Self { player, item })
    }
}

impl PlayerCrafted {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let (count, item) = counted(rest)?;
        Some(Self {
            player,
            item,
            count,
        })
    }
}

impl PlayerDropped {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let (count, item) = counted(rest)?;
        Some(Self {
            player,
            item,
            count,
        })
    }
}

impl PlayerPickedUp {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let (count, item) = counted(rest)?;
        Some(Self {
            player,
            item,
            count,
        })
    }
}

impl PlayerMined {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let block = text(rest)?;
        Some(Self { player, block })
    }
}

impl PlayerBroke {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let item = text(rest)?;
        Some(Self { player, item })
    }
}

impl PlayerInteracted {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let act = text(rest)?;
        Some(Self { player, act })
    }
}

impl PlayerFell {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let blocks = f64::from_le_bytes(rest.try_into().ok()?);
        Some(Self { player, blocks })
    }
}

impl PlayerHurt {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let (chunks, _) = rest.as_chunks::<4>();
        let &[blocked, resisted, absorbed, taken] = chunks else {
            return None;
        };
        let points = f32::from_le_bytes;
        Some(Self {
            player,
            blocked: points(blocked),
            resisted: points(resisted),
            absorbed: points(absorbed),
            taken: points(taken),
        })
    }
}

impl PlayerHit {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let (health, swing) = rest.split_first_chunk::<4>()?;
        Some(Self {
            player,
            health: f32::from_le_bytes(*health),
            swing: swing.first() == Some(&1),
        })
    }
}

impl PlayerDied {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let killer = killer(rest)?;
        Some(Self { player, killer })
    }
}

impl PlayerQuit {
    fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, _) = player(payload)?;
        Some(Self { player })
    }
}

/// Implements `Event` for each fact and lists them by name.
macro_rules! facts {
    ($($event:ident => $name:literal;)*) => {
        $(impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::Fact(Fact::$event(e)) => Some(e),
                    _ => None,
                }
            }
        })*

        /// The event of this name, if it is one of these.
        pub(super) fn fact(event: &str, payload: &[u8]) -> Option<Raised> {
            let fact = match event {
                $($name => Fact::$event($event::from_payload(payload)?),)*
                _ => return None,
            };
            Some(Raised::Fact(fact))
        }
    };
}

facts! {
    PlayerUsed => "orewyn:player/used";
    PlayerCrafted => "orewyn:player/crafted";
    PlayerDropped => "orewyn:player/dropped";
    PlayerPickedUp => "orewyn:player/picked-up";
    PlayerMined => "orewyn:player/mined";
    PlayerBroke => "orewyn:player/broke";
    PlayerInteracted => "orewyn:player/interacted";
    PlayerFell => "orewyn:player/fell";
    PlayerHurt => "orewyn:player/hurt";
    PlayerHit => "orewyn:player/hit";
    PlayerDied => "orewyn:player/died";
    PlayerQuit => "orewyn:player/quit";
}
