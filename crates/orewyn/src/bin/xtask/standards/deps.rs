//! A dependency is stated once, in `[workspace.dependencies]`, and every crate
//! takes it with `workspace = true`. A version written in a crate drifts from
//! the others and can compile a dependency twice. Path dependencies between
//! members may be written directly.

use toml::{Table, Value};

const SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// One problem for each dependency of `member` that states its own source.
pub(super) fn problems(member: &str, manifest: &Table) -> Vec<String> {
    all(manifest)
        .filter(|(_, spec)| !is_shared(spec))
        .map(|(name, _)| {
            format!(
                "{member}: take {name} from [workspace.dependencies] with `{name}.workspace = true`"
            )
        })
        .collect()
}

/// Every dependency of a manifest, of any kind and for any target.
pub(super) fn all(manifest: &Table) -> impl Iterator<Item = (&String, &Value)> {
    let targets = manifest
        .get("target")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(Table::iter)
        .filter_map(|(_, target)| target.as_table());
    std::iter::once(manifest)
        .chain(targets)
        .flat_map(|table| SECTIONS.iter().filter_map(|s| table.get(*s)?.as_table()))
        .flat_map(Table::iter)
}

fn is_shared(spec: &Value) -> bool {
    spec.get("workspace").and_then(Value::as_bool) == Some(true) || spec.get("path").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(manifest: &str) -> usize {
        problems("a", &toml::from_str(manifest).unwrap()).len()
    }

    #[test]
    fn workspace_and_path_dependencies_pass() {
        assert_eq!(
            found("[dependencies]\nserde.workspace = true\nb = { path = \"../b\" }"),
            0
        );
    }

    #[test]
    fn a_version_in_a_crate_is_a_problem() {
        assert_eq!(found("[dependencies]\nserde = \"1\""), 1);
        assert_eq!(found("[dev-dependencies]\nserde = { version = \"1\" }"), 1);
        assert_eq!(
            found("[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\""),
            1
        );
    }
}
