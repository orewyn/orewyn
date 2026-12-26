//! The four lists and their dates, on any text.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use proptest::prelude::*;
use uuid::Uuid;

use super::{Access, AccessFiles, file_time_passed, parse_iso_time};
use crate::model::{ListCall, LiveSettings};

/// Loads the four files with `text` in each; a list that loads is read, changed and,
/// once written, loads again.
fn load(text: &str) -> Result<(), TestCaseError> {
    let Ok(dir) = tempfile::tempdir() else {
        return Err(TestCaseError::fail("no temporary folder"));
    };
    let files = AccessFiles {
        ops: dir.path().join("ops.json"),
        whitelist: dir.path().join("whitelist.json"),
        banned_players: dir.path().join("banned-players.json"),
        banned_ips: dir.path().join("banned-ips.json"),
    };
    for path in [
        &files.ops,
        &files.whitelist,
        &files.banned_players,
        &files.banned_ips,
    ] {
        prop_assert!(std::fs::write(path, text).is_ok());
    }
    let Ok(access) = Access::load(files.clone(), Arc::new(LiveSettings::default())) else {
        return Ok(());
    };
    let _ = access.refusal(Uuid::nil(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    let _ = access.edit_allowlist(ListCall::Get);
    let _ = access.edit_bans(ListCall::Get);
    let _ = access.edit_ip_bans(ListCall::Get);
    access.op(Uuid::max(), "written", 4);
    let _ = access.edit_operators(ListCall::Get);
    prop_assert!(Access::load(files, Arc::new(LiveSettings::default())).is_ok());
    Ok(())
}

proptest! {
    #[test]
    fn any_date_is_an_instant_or_none(text in any::<String>(), made in "[-+0-9]{1,20}[- :TZ.+0-9]{0,40}") {
        for date in [&text, &made] {
            let _ = file_time_passed(date);
            let _ = parse_iso_time(date);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_list_files_are_read_or_refused(
        text in any::<String>(),
        key in "uuid|name|level|bypassesPlayerLimit|ip|expires|created|source|reason",
        value in r#"-?[0-9]{1,19}|"[-+0-9:. TZa-z]{0,40}"|true|null|\[\]|\{\}"#,
    ) {
        load(&text)?;
        load(&format!(
            r#"[{{"uuid":"00000000-0000-0000-0000-000000000000","ip":"127.0.0.1","level":1,"{key}":{value}}}]"#
        ))?;
        load(&format!(r#"[{{"{key}":{value}}}]"#))?;
    }
}
