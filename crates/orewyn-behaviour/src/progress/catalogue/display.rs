use serde_json::Value;

use crate::vanilla::progress::predicate::Compiler;
use crate::vanilla::progress::{Error, Id};

/// The shape of an advancement's frame, which also names its chat message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Frame {
    /// A normal advancement.
    #[default]
    Task,
    /// A goal.
    Goal,
    /// A challenge.
    Challenge,
}

/// How a client shows an advancement.
#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    /// The icon, as the item template JSON (`id`, `count`, `components`).
    pub icon: Value,
    /// The title, as a text component.
    pub title: Value,
    /// The description, as a text component.
    pub description: Value,
    /// The tab background, on roots.
    pub background: Option<Id>,
    /// The frame.
    pub frame: Frame,
    /// Whether completing it shows a toast.
    pub show_toast: bool,
    /// Whether completing it is told to everyone.
    pub announce_to_chat: bool,
    /// Whether it stays unseen until done.
    pub hidden: bool,
}

/// What completing an advancement gives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rewards {
    /// Experience points.
    pub experience: i32,
    /// Loot tables to roll; a loot engine does that.
    pub loot: Vec<Id>,
    /// Recipes to unlock.
    pub recipes: Vec<Id>,
    /// A function to run.
    pub function: Option<Id>,
}

pub(crate) fn display(c: &Compiler<'_>, v: &Value) -> Result<Display, Error> {
    let map = c.object(v)?;
    let need = |key: &str| {
        map.get(key)
            .cloned()
            .ok_or_else(|| c.error(format!("display has no `{key}`")))
    };
    let flag = |key: &str, default| map.get(key).and_then(Value::as_bool).unwrap_or(default);
    let frame = match map.get("frame").and_then(Value::as_str) {
        None | Some("task") => Frame::Task,
        Some("goal") => Frame::Goal,
        Some("challenge") => Frame::Challenge,
        Some(other) => return Err(c.error(format!("unknown frame {other}"))),
    };
    let background = map.get("background").and_then(Value::as_str);
    Ok(Display {
        icon: need("icon")?,
        title: need("title")?,
        description: need("description")?,
        background: background.map(Id::parse).transpose()?,
        frame,
        show_toast: flag("show_toast", true),
        announce_to_chat: flag("announce_to_chat", true),
        hidden: flag("hidden", false),
    })
}

pub(crate) fn rewards(c: &Compiler<'_>, v: &Value) -> Result<Rewards, Error> {
    let map = c.object(v)?;
    let ids = |key: &str| -> Result<Vec<Id>, Error> {
        let list = map.get(key).and_then(Value::as_array);
        list.into_iter()
            .flatten()
            .map(|v| {
                let text = v
                    .as_str()
                    .ok_or_else(|| c.error("a reward is not a name"))?;
                Id::parse(text)
            })
            .collect()
    };
    let experience = map.get("experience").and_then(Value::as_i64).unwrap_or(0);
    let function = map.get("function").and_then(Value::as_str);
    Ok(Rewards {
        experience: i32::try_from(experience).map_err(|_| c.error("experience out of range"))?,
        loot: ids("loot")?,
        recipes: ids("recipes")?,
        function: function.map(Id::parse).transpose()?,
    })
}
