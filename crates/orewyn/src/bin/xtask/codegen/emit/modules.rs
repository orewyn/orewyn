//! Module files: one file per type and per packet, plus the module roots.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::{HEADER, camel, items, union};
use crate::codegen::schema::{Packet, Schema, TypeDef};

const PRELUDE: &str = "use crate::protocol::generated::prelude::*;\n\n";

/// `minecraft:set_entity_data` or `CamelName` to a file name.
fn snake(name: &str) -> String {
    let base = name
        .rsplit(':')
        .next()
        .unwrap_or(name)
        .replace(['/', '.', '-'], "_");
    let mut out = String::new();
    for (i, c) in base.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Every generated file, by path below `generated/`.
pub fn files(
    schema: &Schema,
    protocol: u32,
    version_name: &str,
    states: &[&str],
) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    files.insert(
        "mod.rs".to_owned(),
        super::root::mod_file(schema, protocol, version_name, states),
    );
    type_files(schema, &mut files);
    for state in states {
        state_files(schema, state, &mut files);
    }
    files
}

fn type_files(schema: &Schema, files: &mut BTreeMap<String, String>) {
    let mut types_mod =
        format!("{HEADER}//! Shared types, defined once in `schema/java/types.toml`.\n\n");
    for t in &schema.types {
        let file = snake(t.name());
        let _ = writeln!(types_mod, "mod {file};\npub use {file}::*;");
        let mut out = format!("{HEADER}//! The `{}` type.\n\n{PRELUDE}", t.name());
        type_item(&mut out, t);
        files.insert(format!("types/{file}.rs"), out);
    }
    files.insert("types/mod.rs".to_owned(), types_mod);
}

fn type_item(out: &mut String, t: &TypeDef) {
    match t {
        TypeDef::Struct { name, doc, fields } => {
            items::emit_struct(
                out,
                name,
                doc.as_deref(),
                fields,
                &format!("The `{name}` type."),
            );
        }
        TypeDef::Enum {
            name,
            doc,
            repr,
            values,
        } => items::emit_enum(out, name, doc.as_deref(), repr, values),
        TypeDef::Union {
            name,
            doc,
            tag,
            variants,
            fallback,
        } => {
            union::Union {
                name,
                doc: doc.as_deref(),
                tag,
                variants,
                fallback: fallback.as_ref(),
            }
            .emit(out);
        }
        TypeDef::RegistryId { name, registry } => items::emit_registry_id(out, name, registry),
    }
}

fn state_files(schema: &Schema, state: &str, files: &mut BTreeMap<String, String>) {
    files.insert(
        format!("{state}/mod.rs"),
        format!(
            "{HEADER}//! Packets of the `{state}` state.\n\npub mod clientbound;\npub mod serverbound;\n\npub use clientbound::Any as Clientbound;\npub use serverbound::Any as Serverbound;\n"
        ),
    );
    for dir in ["clientbound", "serverbound"] {
        let packets: Vec<&Packet> = schema
            .packets
            .iter()
            .filter(|p| p.state == state && p.direction == dir)
            .collect();
        let mut dir_mod = format!(
            "{HEADER}//! {} packets of the `{state}` state.\n\n",
            camel(dir)
        );
        for p in &packets {
            let file = snake(&p.name);
            let _ = writeln!(dir_mod, "mod {file};\npub use {file}::{};", camel(&p.name));
            files.insert(
                format!("{state}/{dir}/{file}.rs"),
                packet_file(state, dir, p),
            );
        }
        dir_mod.push('\n');
        dir_mod.push_str(PRELUDE);
        super::any::emit_any(&mut dir_mod, state, dir, &packets);
        files.insert(format!("{state}/{dir}/mod.rs"), dir_mod);
    }
}

fn packet_file(state: &str, dir: &str, p: &Packet) -> String {
    let name = camel(&p.name);
    let mut out = format!("{HEADER}//! The `{}` packet.\n\n{PRELUDE}", p.name);
    items::emit_struct(
        &mut out,
        &name,
        p.doc.as_deref(),
        &p.fields,
        &format!("The `{}` packet ({dir}, ID {:#04x}).", p.name, p.id),
    );
    let _ = write!(
        out,
        "impl Packet for {name} {{
    const ID: i32 = {id:#04x};
    const NAME: &'static str = \"{vanilla}\";
    const STATE: State = State::{state_c};
    const DIRECTION: Direction = Direction::{dir_c};
    type StateMarker = marker::{state_c};
    type DirectionMarker = marker::{dir_c};
}}
",
        id = p.id,
        vanilla = p.name,
        state_c = camel(state),
        dir_c = camel(dir),
    );
    out
}
