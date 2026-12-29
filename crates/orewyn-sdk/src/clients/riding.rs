//! What a player sits on.

use crate::Uuid;
use crate::Vec3;
use alloc::borrow::ToOwned;
use alloc::string::String;

/// A vehicle, as one of its riders has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ride {
    /// The ID of the vehicle's type, such as `minecraft:oak_boat`.
    pub kind: String,
    /// The UUID that clients know it by.
    pub uuid: Uuid,
    /// Where the instance has it.
    pub position: Vec3,
    /// Whether this player steers it.
    pub steering: bool,
}

#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "used by the world calls")
)]
impl Ride {
    /// `None` for the empty text of a player on foot.
    pub(crate) fn from_text(text: &str) -> Option<Self> {
        let of = |key: &str| {
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find_map(|(k, v)| (k == key).then_some(v))
        };
        let number = |key: &str| of(key)?.parse::<f64>().ok();
        Some(Self {
            kind: of("kind")?.to_owned(),
            uuid: of("uuid")?.parse().ok()?,
            position: ([number("x")?, number("y")?, number("z")?]).into(),
            steering: of("steering") == Some("true"),
        })
    }
}

#[cfg(orewyn_worlds)]
impl crate::Ctx {
    /// What a player sits on, as of the start of this tick. It is `None` on foot. You can call
    /// it in decide.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn riding(
        &self,
        player: crate::handles::PlayerHandle,
    ) -> Result<Option<Ride>, crate::Error> {
        let text = crate::world::host::clients::read::riding(player.to_wit())?;
        Ok(Ride::from_text(&text))
    }
}

#[cfg(test)]
mod tests {
    use super::Ride;

    #[test]
    fn the_text_of_the_host_reads_as_a_ride() {
        let ride = Ride::from_text(
            "kind=minecraft:oak_boat\nuuid=069a79f444e94726a5befca90e38aaf5\nx=1\ny=2.5\nz=-3\nsteering=true",
        );
        assert_eq!(
            ride.map(|r| (r.position, r.steering)),
            Some(([1.0, 2.5, -3.0].into(), true))
        );
        assert_eq!(Ride::from_text(""), None);
    }
}
