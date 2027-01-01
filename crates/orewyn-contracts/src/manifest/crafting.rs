//! `crafting`: the items whose crafting grids a plugin answers where no recipe takes them
//! ([ADR-3623](../../../../docs/adr/ADR-3623-a-plugin-answers-a-crafting-grid-that-no-recipe-takes.md)).

use crate::plugin::manifest::{Manifest, is_identifier};

/// What a plugin needs to decide what a grid makes: the same as to add a recipe.
const PERMISSION: &str = "host:recipes/write";

/// What is wrong with the crafting items of a manifest, if anything.
pub(super) fn check(m: &Manifest) -> Result<(), String> {
    if m.crafting.is_empty() {
        return Ok(());
    }
    if !m.permissions.request.contains(PERMISSION) {
        return Err(format!("crafting needs the permission `{PERMISSION}`"));
    }
    match m.crafting.iter().find(|item| !is_identifier(item)) {
        Some(item) => Err(format!(
            "crafting: `{item}` is not an item, such as `minecraft:filled_map`"
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use crate::plugin::Manifest;

    #[test]
    fn crafting_names_items_and_needs_the_permission() {
        let parse = |permission: &str, item: &str| {
            let text = format!(
                "id = \"a:b\"\nversion = \"1.0.0\"\ncrafting = [\"{item}\"]\n\
                 [permissions]\nrequest = [{permission}]\n"
            );
            Manifest::parse(&text).map_err(|e| e.to_string())
        };
        let held = "\"host:recipes/write\"";
        assert!(parse(held, "minecraft:filled_map").is_ok());
        let cases = [
            ("", "minecraft:filled_map", "needs the permission"),
            (held, "filled_map", "is not an item"),
        ];
        for (permission, item, why) in cases {
            let error = parse(permission, item).expect_err(item);
            assert!(error.contains(why), "{error}");
        }
    }
}
