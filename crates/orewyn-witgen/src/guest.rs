//! Guest bindings: the Rust side of one world, for plugins written in Rust.
//! The platform's own worlds come from `wit_bindgen::generate!` in `orewyn-shared`.

use anyhow::{Context, Result, bail};
use wit_bindgen_core::{Files, WorldGenerator};
use wit_parser::WorldId;

use crate::model::Wit;

/// The guest bindings of one world, as Rust text. `module` is the path of
/// the module that holds the text, as seen from the plugin's code.
pub fn world_bindings(wit: &mut Wit, name: &str, id: WorldId, module: &str) -> Result<String> {
    let opts = wit_bindgen_rust::Opts {
        pub_export_macro: true,
        default_bindings_module: Some(module.to_owned()),
        generate_all: true,
        ..Default::default()
    };
    let mut generator = opts.build();
    let mut files = Files::default();
    generator
        .generate(&mut wit.resolve, id, &mut files)
        .with_context(|| format!("generating the guest bindings of world {name}"))?;
    let mut parts = files.iter();
    let (Some((_, bytes)), None) = (parts.next(), parts.next()) else {
        bail!("world {name} gave more than one file");
    };
    Ok(String::from_utf8(bytes.to_vec())?)
}
