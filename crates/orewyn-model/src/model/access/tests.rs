#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use super::*;

/// The files that a vanilla server writes.
const BANNED: &str = r#"[{"uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","name":"Notch","created":"2025-01-01 10:00:00 +0100","source":"Server","expires":"forever","reason":"Banned by an operator."}]"#;
const OPS: &str = r#"[{"uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","name":"Notch","level":4,"bypassesPlayerLimit":false}]"#;

pub(super) fn files(dir: &std::path::Path) -> AccessFiles {
    AccessFiles {
        ops: dir.join("ops.json"),
        whitelist: dir.join("whitelist.json"),
        banned_players: dir.join("banned-players.json"),
        banned_ips: dir.join("banned-ips.json"),
    }
}

fn on() -> Arc<LiveSettings> {
    Arc::new(LiveSettings::new([Setting::UseAllowlist(true)]))
}

#[test]
fn vanilla_files_are_read_and_changes_are_written_back() {
    let dir = std::env::temp_dir().join(format!("orewyn-access-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ops.json"), OPS).unwrap();
    std::fs::write(dir.join("banned-players.json"), BANNED).unwrap();
    let access = Access::load(files(&dir), Arc::default()).unwrap();
    let notch = Uuid::from_u128(0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5);
    let here = IpAddr::from([127, 0, 0, 1]);
    assert_eq!(access.level(notch), 4);
    assert_eq!(
        access.refusal(notch, here),
        Some(Refusal::Banned("Banned by an operator.".into()))
    );
    assert!(access.pardon("notch"));
    access.ban_address(
        here,
        BanBy {
            source: "Server",
            reason: "x",
        },
    );
    let again = Access::load(files(&dir), on()).unwrap();
    assert_eq!(
        again.refusal(notch, here),
        Some(Refusal::BannedAddress("x".into()))
    );
    assert_eq!(
        again.refusal(Uuid::nil(), IpAddr::from([10, 0, 0, 1])),
        Some(Refusal::NotWhitelisted)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_level_over_four_is_refused() {
    let dir = std::env::temp_dir().join(format!("orewyn-access-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ops.json"), OPS.replace(":4,", ":5,")).unwrap();
    assert!(Access::load(files(&dir), Arc::default()).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
