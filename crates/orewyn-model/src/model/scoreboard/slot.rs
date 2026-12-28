//! The display slots, which vanilla names and numbers.

/// Where a client shows an objective: vanilla's number of the slot.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct Slot(u8);

impl Slot {
    /// Beside the names in the tab list.
    pub const LIST: Self = Self(0);
    /// At the side of the screen.
    pub const SIDEBAR: Self = Self(1);
    /// Under the name tags.
    pub const BELOW_NAME: Self = Self(2);
    /// The number of the sidebar of the first team colour.
    const FIRST_TEAM: u8 = 3;

    /// The slot that vanilla names `list`, `sidebar`, `below_name` or `sidebar.team.red`.
    ///
    /// # Errors
    ///
    /// No slot has the name.
    pub fn parse(name: &str) -> Result<Self, String> {
        let team = || {
            let color = name.strip_prefix("sidebar.team.")?;
            let at = crate::model::TEAM_COLORS.iter().position(|c| *c == color)?;
            u8::try_from(at).ok().map(|at| Self(Self::FIRST_TEAM + at))
        };
        match name {
            "list" => Ok(Self::LIST),
            "sidebar" => Ok(Self::SIDEBAR),
            "below_name" => Ok(Self::BELOW_NAME),
            _ => team().ok_or_else(|| format!("no display slot `{name}`")),
        }
    }

    /// The name that [`Self::parse`] reads.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::LIST => "list".to_owned(),
            Self::SIDEBAR => "sidebar".to_owned(),
            Self::BELOW_NAME => "below_name".to_owned(),
            Self(team) => {
                let color = crate::model::TEAM_COLORS.get(usize::from(team - Self::FIRST_TEAM));
                format!("sidebar.team.{}", color.unwrap_or(&"white"))
            }
        }
    }

    /// Whether a client draws it at the side of the screen: the sidebar or a team's.
    #[must_use]
    pub fn is_sidebar(self) -> bool {
        self == Self::SIDEBAR || self.0 >= Self::FIRST_TEAM
    }

    /// The number that the client knows the slot by.
    #[must_use]
    pub fn number(self) -> i32 {
        i32::from(self.0)
    }
}
