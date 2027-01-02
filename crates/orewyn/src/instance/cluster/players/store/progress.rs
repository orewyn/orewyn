//! Statistics and advancements in the player file of the service
//! ([ADR-0459](../../../../../../docs/adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)).

use uuid::Uuid;

use super::super::PlayerHolds;
use super::MAX_DATA;
use crate::instance::advancements::{AdvancementFiles, Text};
use crate::model::statistics::Statistics;
use crate::storage::anvil::{ProgressFile, WorldFolder, progress_text, with_progress_text};

/// The counters in `data`; empty if it has none or they cannot be read, which is
/// logged, as for a local file.
pub(super) fn statistics(data: Option<&[u8]>, uuid: Uuid) -> Statistics {
    let text = data.map(|d| progress_text(d, uuid, ProgressFile::Statistics));
    let read = match text {
        None | Some(Ok(None)) => return Statistics::default(),
        Some(Err(e)) => Err(e.to_string()),
        Some(Ok(Some(text))) => Statistics::from_json(&text).map_err(|e| e.to_string()),
    };
    match read {
        Ok((statistics, _)) => statistics,
        Err(e) => {
            tracing::error!(user.id = %uuid, exception.message = %e, "cannot read the statistics");
            Statistics::default()
        }
    }
}

/// Adds to `data` what it lacks and the local files have: a player who joins the
/// cluster, or whom an older instance saved. A local file that cannot be read, or
/// that would take the player over [`MAX_DATA`], is logged and left out: it must
/// not keep the player out, nor stop their later saves.
pub(super) fn seed(
    data: &mut Option<Vec<u8>>,
    uuid: Uuid,
    folder: &WorldFolder,
    data_version: i32,
) -> Result<(), String> {
    for file in [ProgressFile::Statistics, ProgressFile::Advancements] {
        let held = data.as_deref().map(|d| progress_text(d, uuid, file));
        let held = held.transpose().map_err(|e| e.to_string())?;
        if held.flatten().is_some() {
            continue;
        }
        let Some(text) = local(folder, uuid, file, data_version) else {
            continue;
        };
        let with = with_progress_text(data.as_deref(), uuid, file, &text);
        let with = with.map_err(|e| e.to_string())?;
        if with.len() > MAX_DATA {
            tracing::error!(
                user.id = %uuid,
                file.path = ?file,
                "left out of the cluster: over {MAX_DATA} bytes"
            );
        } else {
            *data = Some(with);
        }
    }
    Ok(())
}

/// The text of a local file, if there is one that can be read.
fn local(folder: &WorldFolder, uuid: Uuid, file: ProgressFile, version: i32) -> Option<String> {
    match file {
        ProgressFile::Statistics => {
            let statistics = folder.read_statistics(uuid);
            (!statistics.is_empty()).then(|| statistics.to_json(version))
        }
        ProgressFile::Advancements => folder.read_advancements(uuid).unwrap_or_else(|e| {
            tracing::error!(
                user.id = %uuid,
                exception.message = %e,
                "cannot read the advancements"
            );
            None
        }),
    }
}

impl AdvancementFiles for PlayerHolds {
    fn read(&self, uuid: Uuid) -> Result<Option<String>, String> {
        let data = self.held(uuid)?;
        let text = data.map(|d| progress_text(&d, uuid, ProgressFile::Advancements));
        Ok(text.transpose().map_err(|e| e.to_string())?.flatten())
    }

    // At once: it only changes memory, and must not come after the player is given up.
    fn write(&self, uuid: Uuid, json: Text) -> Result<(), String> {
        self.replace(uuid, |before| {
            with_progress_text(before, uuid, ProgressFile::Advancements, &json())
                .map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;
    use crate::model::statistics::StatType;

    #[test]
    fn local_files_fill_only_what_the_service_lacks() {
        let dir = tempfile::tempdir().unwrap();
        let folder = WorldFolder::new(dir.path());
        let uuid = Uuid::from_u128(7);
        let mut data = None;
        seed(&mut data, uuid, &folder, 1).unwrap();
        assert_eq!(data, None, "a new player stays new");

        let mut local = Statistics::default();
        local.add(StatType::Custom, "minecraft:jump", 3);
        folder.write_statistics(uuid, &local, 1).unwrap();
        // Longer than an NBT string can be.
        let advancements = format!("{{\"x\":\"{}\"}}", "a".repeat(70_000));
        folder.write_advancements(uuid, &advancements).unwrap();
        seed(&mut data, uuid, &folder, 1).unwrap();
        let held = data.clone().unwrap();
        let jumps = statistics(Some(&held), uuid).get(StatType::Custom, "minecraft:jump");
        assert_eq!(jumps, 3);
        let text = progress_text(&held, uuid, ProgressFile::Advancements).unwrap();
        assert_eq!(text, Some(advancements));

        // What the service has wins over a stale local file.
        local.add(StatType::Custom, "minecraft:jump", 1);
        folder.write_statistics(uuid, &local, 1).unwrap();
        seed(&mut data, uuid, &folder, 1).unwrap();
        assert_eq!(data, Some(held));
    }

    #[test]
    fn a_bad_or_huge_local_file_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let folder = WorldFolder::new(dir.path());
        let uuid = Uuid::from_u128(8);
        // Not text, so it cannot be read.
        folder.write_advancements(uuid, "{}").unwrap();
        let path = dir.path().join(format!("players/advancements/{uuid}.json"));
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        let mut data = None;
        seed(&mut data, uuid, &folder, 1).unwrap();
        assert_eq!(data, None);

        // Random enough not to compress under the limit.
        let mut n = 1_u64;
        let noise: String = (0..5_000_000)
            .map(|_| {
                n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                char::from(b'!' + u8::try_from((n >> 40) % 90).unwrap())
            })
            .collect();
        folder.write_advancements(uuid, &noise).unwrap();
        seed(&mut data, uuid, &folder, 1).unwrap();
        assert_eq!(data, None);
    }
}
