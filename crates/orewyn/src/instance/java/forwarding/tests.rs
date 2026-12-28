use super::*;
use crate::edge::forwarding::sign;

fn signed(s: &ForwardingSecret) -> Vec<u8> {
    sign(s, b"x")
}

#[test]
fn the_variable_wins_and_the_file_is_trimmed() {
    let file = std::env::temp_dir().join(format!("orewyn-secret-{}", std::process::id()));
    std::fs::write(&file, "secret-from-file\n").unwrap();
    let want = |text: &str| signed(&ForwardingSecret::new(text).unwrap());
    let from_file = secret(None, &file).unwrap();
    let from_variable = secret(Some("secret-from-variable".into()), &file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(signed(&from_file), want("secret-from-file"));
    assert_eq!(signed(&from_variable), want("secret-from-variable"));
}

#[test]
fn a_missing_or_short_secret_stops_the_start() {
    let missing = Path::new("/nonexistent/forwarding.secret");
    assert!(secret(None, missing).is_err());
    assert!(secret(Some("  \n".into()), missing).is_err());
    assert!(secret(Some("elevenbytes".into()), missing).is_err());
    assert!(secret(Some("twelve bytes".into()), missing).is_ok());
}

#[test]
fn debug_hides_the_secret() {
    let s = ForwardingSecret::new("hunter2hunter2").unwrap();
    assert_eq!(format!("{s:?}"), "ForwardingSecret(..)");
}
