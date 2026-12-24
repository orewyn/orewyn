//! Health, food and experience as `key=value` lines.

use crate::model::{BodyChange, Vitals};
use crate::plugin::contracts::ContractError;

use super::failed;

pub(super) fn text(v: &Vitals) -> String {
    format!(
        "health={}\nmax-health={}\nabsorption={}\nfood={}\nsaturation={}\nlevel={}\nprogress={}\ntotal={}",
        v.health, v.max_health, v.absorption, v.food, v.saturation, v.level, v.progress, v.total
    )
}

pub(super) fn parse(lines: &str) -> Result<BodyChange, ContractError> {
    let (mut health, mut food, mut saturation) = (None, None, None);
    let (mut level, mut progress) = (None, None);
    for line in lines.lines().filter(|l| !l.is_empty()) {
        let wrong = || failed(format!("`{line}` cannot be set"));
        let (key, value) = line.split_once('=').ok_or_else(wrong)?;
        let number = || value.parse::<f32>().ok().filter(|v| v.is_finite());
        match key {
            "health" => health = Some(number().filter(|v| *v >= 0.0).ok_or_else(wrong)?),
            "food" => {
                let points = value.parse().ok().filter(|v| *v <= 20);
                food = Some(points.ok_or_else(wrong)?);
            }
            "saturation" => {
                saturation = Some(number().filter(|v| *v >= 0.0).ok_or_else(wrong)?);
            }
            "level" => {
                let levels = value.parse().ok().filter(|v| i32::try_from(*v).is_ok());
                level = Some(levels.ok_or_else(wrong)?);
            }
            "progress" => {
                let part = number().filter(|v| (0.0..1.0).contains(v));
                progress = Some(part.ok_or_else(wrong)?);
            }
            _ => return Err(wrong()),
        }
    }
    Ok(BodyChange::Vitals {
        health,
        food,
        saturation,
        level,
        progress,
    })
}
