//! The Minecraft version this release is made for, from `schema/java/version.toml`.

include!(concat!(env!("OUT_DIR"), "/version.rs"));

/// What `/version` and `/proxy-version` say of the program that answers.
#[must_use]
pub fn lines(orewyn: &str, commit: &str) -> [String; 3] {
    [
        format!("Minecraft version: {VERSION_NAME}"),
        format!("Orewyn version: {orewyn}"),
        format!("Orewyn commit: {commit}"),
    ]
}
