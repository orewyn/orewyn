//! The scoreboard of the instance: objectives, scores, triggers, display slots and teams
//! that every player, every selector and every plugin share (`host:scoreboard`). Reading needs
//! `host:scoreboard/read`, and you can call it in decide. Changing needs
//! `host:scoreboard/write`.
//!
//! A change applies after this tick's calls, in the order asked, and a read in the same call
//! does not see it. A change that cannot apply, such as for an objective that is not there,
//! is logged and dropped. The sidebar that [`board`](crate::display::board) shows one player
//! takes the place of the shared one for that player.
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::scoreboard::{DisplaySlot, Objective};
//!
//! fn kills(ctx: &mut Ctx, player: &str) -> Result<(), Error> {
//!     ctx.set_objective("kills", &Objective::new("Kills"))?;
//!     ctx.set_score_display(&DisplaySlot::Sidebar, "kills")?;
//!     ctx.add_score(player, "kills", 1)
//! }
//! # let _ = kills;
//! ```
//!
//! An objective counts nothing by itself: its criterion is kept for the plugin that does.
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::scoreboard::{NumberFormat, Objective};
//!
//! fn deaths(ctx: &mut Ctx, player: &str) -> Result<(), Error> {
//!     ctx.set_objective("deaths", &Objective::new("Deaths"))?;
//!     ctx.set_objective_criterion("deaths", "deathCount")?;
//!     let red = NumberFormat::Styled(Text::from("").color("red"));
//!     ctx.set_objective_format("deaths", Some(&red))?;
//!     ctx.set_score_name(player, "deaths", Some(&Text::from("You")))
//! }
//! # let _ = deaths;
//! ```
//!
//! A team:
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::scoreboard::Team;
//!
//! fn red(ctx: &mut Ctx, player: &str) -> Result<(), Error> {
//!     ctx.set_instance_team("red", &Team::new().color("red").no_friendly_fire())?;
//!     ctx.add_team_member("red", player)
//! }
//! # let _ = red;
//! ```

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;

use crate::text::Text;
pub use orewyn_shared::world::Score;

mod looks;
pub use looks::{NumberFormat, ObjectiveDetails, ScoreLooks};

mod team;
pub use team::{Team, TeamInfo, Who};

/// How an objective looks and who changes its scores.
#[derive(Debug, Clone)]
pub struct Objective {
    /// The line that a player sees above the scores.
    pub title: Text,
    /// Whether the tab list draws the numbers as hearts.
    pub hearts: bool,
    /// Whether it is a trigger: a player changes the score once for each time you enable it.
    pub trigger: bool,
}

impl Objective {
    /// An objective with numbers that is not a trigger.
    #[must_use]
    pub fn new(title: impl Into<Text>) -> Self {
        Self {
            title: title.into(),
            hearts: false,
            trigger: false,
        }
    }

    /// Draws the numbers in the tab list as hearts.
    #[must_use]
    pub fn hearts(mut self) -> Self {
        self.hearts = true;
        self
    }

    /// Makes it a trigger.
    #[must_use]
    pub fn trigger(mut self) -> Self {
        self.trigger = true;
        self
    }
}

/// An objective as [`Ctx::objectives`](crate::ctx::Ctx::objectives) lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveInfo {
    /// Its name.
    pub name: String,
    /// Its title without colors.
    pub title: String,
    /// Whether the tab list draws the numbers as hearts.
    pub hearts: bool,
    /// Whether it is a trigger.
    pub trigger: bool,
}

/// Where players see an objective.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DisplaySlot {
    /// Beside the names in the tab list.
    List,
    /// At the side of the screen.
    Sidebar,
    /// Under the name tags.
    BelowName,
    /// The sidebar of the players in a team of a color such as `red` or `dark_blue`.
    TeamSidebar(String),
}

impl DisplaySlot {
    /// The name that vanilla gives the slot.
    #[must_use]
    pub fn name(&self) -> Cow<'static, str> {
        match self {
            Self::List => "list".into(),
            Self::Sidebar => "sidebar".into(),
            Self::BelowName => "below_name".into(),
            Self::TeamSidebar(color) => format!("sidebar.team.{color}").into(),
        }
    }
}

#[cfg(orewyn_worlds)]
mod calls;
#[cfg(orewyn_worlds)]
mod look_calls;
#[cfg(orewyn_worlds)]
mod team_calls;
