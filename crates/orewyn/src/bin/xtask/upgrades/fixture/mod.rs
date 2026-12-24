//! The blocks and entities that every old world holds, placed with console commands whose
//! syntax differs by version. The blocks stand in a row on a stone platform,
//! the entities in rows on another.

mod blocks;
mod entities;
mod item;

use anyhow::{Context, Result};

/// The version of the server that runs the commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Era((u32, u32, u32));

impl Era {
    pub fn of(version: &str) -> Result<Self> {
        let mut parts = version.split('.').map(str::parse::<u32>);
        let mut next = || parts.next().unwrap_or(Ok(0));
        let parsed = (next(), next(), next());
        match parsed {
            (Ok(a), Ok(b), Ok(c)) => Some(Self((a, b, c))),
            _ => None,
        }
        .with_context(|| format!("{version:?} is not a release"))
    }

    fn since(self, a: u32, b: u32, c: u32) -> bool {
        self.0 >= (a, b, c)
    }

    /// Item data is components, not a tag.
    fn components(self) -> bool {
        self.since(1, 20, 5)
    }

    /// Text is SNBT, not a JSON string; enchantments lost `levels`.
    fn text_is_snbt(self) -> bool {
        self.since(1, 21, 5)
    }

    fn text(self, text: &str) -> String {
        if self.text_is_snbt() {
            format!("{{text:\"{text}\"}}")
        } else {
            format!("'{{\"text\":\"{text}\"}}'")
        }
    }
}

/// The command that stops random ticks.
pub fn no_random_ticks(era: Era) -> String {
    let rule = if era.since(1, 21, 11) {
        "random_tick_speed"
    } else {
        "randomTickSpeed"
    };
    format!("gamerule {rule} 0")
}

/// The height of the platform's top.
const Y: i32 = 120;

/// Each command and what the server answers when it worked.
pub fn commands(era: Era) -> Vec<(String, &'static str)> {
    let blocks = blocks::all(era);
    let width = i32::try_from(blocks.len()).unwrap_or(0) * 2;
    let mut out = vec![(
        format!("fill -2 {} -2 {width} {} 2 minecraft:stone", Y - 1, Y - 1),
        "Successfully filled",
    )];
    for (i, block) in (0..).zip(blocks) {
        let x = i * 2;
        out.push((
            format!("setblock {x} {Y} 0 minecraft:{block}"),
            "Changed the block",
        ));
    }
    let on_grass_block = format!(
        "setblock {} {} 0 minecraft:{}",
        width - 2,
        Y + 1,
        blocks::grass(era)
    );
    out.push((on_grass_block, "Changed the block"));
    out.extend(entities::commands(era));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eras_order_releases_across_the_version_schemes() {
        let era = |v| Era::of(v).unwrap();
        assert!(!era("1.20.4").components() && era("1.20.5").components());
        assert!(era("26.4").text_is_snbt());
        assert!(Era::of("25w14a").is_err());
    }

    #[test]
    fn item_syntax_follows_the_era() {
        let chest = |v| commands(Era::of(v).unwrap())[1].0.clone();
        assert!(chest("1.18.2").contains("tag:{display:{Name:'{\"text\":"));
        assert!(chest("1.20.6").contains("\"minecraft:enchantments\":{levels:"));
        assert!(chest("26.4").contains("\"minecraft:custom_name\":{text:"));
    }
}
