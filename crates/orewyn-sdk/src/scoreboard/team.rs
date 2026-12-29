//! The teams of the instance.

use alloc::string::{String, ToString};

pub use crate::display::Who;
use crate::text::Text;

/// A team of the instance, which every player and every selector shares. A new one has no
/// colour, lets its members hurt each other and lets them see each other when invisible, as
/// vanilla's does.
///
/// [`Team`](crate::display::Team) of [`display`](crate::display) is what one player sees,
/// and takes this one's place for that player.
#[derive(Debug, Clone)]
pub struct Team {
    /// The name that players see. `None` shows the team's name.
    pub title: Option<Text>,
    /// Text before each member's name.
    pub prefix: Text,
    /// Text after each member's name.
    pub suffix: Text,
    /// A colour name such as `red`, or empty for none.
    pub color: String,
    /// Whether members can hurt each other.
    pub friendly_fire: bool,
    /// Whether members see each other when invisible.
    pub see_invisible: bool,
    /// Who sees the members' name tags.
    pub name_tags: Who,
    /// Whom the members push and are pushed by.
    pub collision: Who,
    /// Who reads that a member died. [`Who::OwnTeam`] leaves out the player that died, which
    /// has its death screen.
    pub death_messages: Who,
}

impl Default for Team {
    fn default() -> Self {
        Self {
            title: None,
            prefix: Text::plain(""),
            suffix: Text::plain(""),
            color: String::new(),
            friendly_fire: true,
            see_invisible: true,
            name_tags: Who::Everyone,
            collision: Who::Everyone,
            death_messages: Who::Everyone,
        }
    }
}

impl Team {
    /// A team as a new one in vanilla.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the name that players see.
    #[must_use]
    pub fn title(mut self, title: impl Into<Text>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the text before each member's name.
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<Text>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// Sets the text after each member's name.
    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<Text>) -> Self {
        self.suffix = suffix.into();
        self
    }

    /// Sets the colour of the members' names.
    #[must_use]
    pub fn color(mut self, color: &str) -> Self {
        self.color = color.to_string();
        self
    }

    /// Keeps members from hurting each other.
    #[must_use]
    pub fn no_friendly_fire(mut self) -> Self {
        self.friendly_fire = false;
        self
    }

    /// Keeps members from seeing each other when invisible.
    #[must_use]
    pub fn hide_invisible(mut self) -> Self {
        self.see_invisible = false;
        self
    }

    /// Sets who sees the members' name tags.
    #[must_use]
    pub fn name_tags(mut self, who: Who) -> Self {
        self.name_tags = who;
        self
    }

    /// Sets whom the members push.
    #[must_use]
    pub fn collides_with(mut self, who: Who) -> Self {
        self.collision = who;
        self
    }

    /// Sets who reads that a member died.
    #[must_use]
    pub fn death_messages(mut self, who: Who) -> Self {
        self.death_messages = who;
        self
    }
}

/// A team as [`Ctx::instance_teams`](crate::ctx::Ctx::instance_teams) lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamInfo {
    /// Its name.
    pub name: String,
    /// The name that players see.
    pub title: Text,
    /// Text before each member's name.
    pub prefix: Text,
    /// Text after each member's name.
    pub suffix: Text,
    /// A colour name, or empty for none.
    pub color: String,
    /// Whether members can hurt each other.
    pub friendly_fire: bool,
    /// Whether members see each other when invisible.
    pub see_invisible: bool,
    /// Who sees the members' name tags.
    pub name_tags: Who,
    /// Whom the members push.
    pub collision: Who,
    /// Who reads that a member died.
    pub death_messages: Who,
}

impl TeamInfo {
    /// The team as [`Ctx::set_instance_team`](crate::ctx::Ctx::set_instance_team) takes it,
    /// to change one thing of it and write it back.
    #[must_use]
    pub fn team(&self) -> Team {
        Team {
            title: Some(self.title.clone()),
            prefix: self.prefix.clone(),
            suffix: self.suffix.clone(),
            color: self.color.clone(),
            friendly_fire: self.friendly_fire,
            see_invisible: self.see_invisible,
            name_tags: self.name_tags,
            collision: self.collision,
            death_messages: self.death_messages,
        }
    }
}
