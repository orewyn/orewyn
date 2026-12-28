//! Loading and checking the schema files.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::raw::{RawField, RawPacket, RawStateFile, RawTypes, RawUnion};
use super::{Fallback, Field, Packet, Schema, TypeDef, Variant, Versions};
use crate::ty::Ty;

pub const STATES: [&str; 5] = ["handshake", "status", "login", "configuration", "play"];

fn fields(raw: Vec<RawField>) -> Result<Vec<Field>> {
    let fields: Vec<Field> = raw
        .into_iter()
        .map(|f| {
            check_ident(&f.name)?;
            let ty = Ty::parse(&f.ty).with_context(|| format!("field {}", f.name))?;
            Ok(Field {
                name: f.name,
                ty,
                doc: f.doc,
            })
        })
        .collect::<Result<_>>()?;
    check_flags(&fields)?;
    Ok(fields)
}

/// `flag` and `if_flag` fields need a `flags` byte before them.
fn check_flags(fields: &[Field]) -> Result<()> {
    let mut seen = false;
    for f in fields {
        match f.ty {
            Ty::Flags(_) => seen = true,
            Ty::Flag(_) | Ty::IfFlag(..) if !seen => {
                bail!("field {} needs a `flags` field before it", f.name);
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_ident(name: &str) -> Result<()> {
    const KEYWORDS: [&str; 12] = [
        "type", "match", "move", "ref", "self", "use", "loop", "box", "fn", "mod", "in", "where",
    ];
    if KEYWORDS.contains(&name)
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        bail!("{name:?} is not a valid snake_case field name");
    }
    Ok(())
}

fn in_range(v: Versions, protocol: u32) -> bool {
    v[0] <= protocol && protocol <= v[1]
}

/// `<base>.toml`, if it exists, then every `.toml` file in `<base>/`, in name order.
fn topic_files(dir: &Path, base: &str) -> Vec<PathBuf> {
    let first = dir.join(format!("{base}.toml"));
    let mut paths: Vec<PathBuf> = Vec::new();
    if first.exists() {
        paths.push(first);
    }
    if let Ok(entries) = fs::read_dir(dir.join(base)) {
        let mut more: Vec<_> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        more.sort();
        paths.extend(more);
    }
    paths
}

/// Reads `types.toml` and every file in `types/`, in name order.
fn read_types(dir: &Path) -> Result<RawTypes> {
    let mut all = RawTypes::default();
    for path in topic_files(dir, "types") {
        let raw: RawTypes = toml::from_str(&fs::read_to_string(&path)?)
            .with_context(|| path.display().to_string())?;
        all.structs.extend(raw.structs);
        all.enums.extend(raw.enums);
        all.unions.extend(raw.unions);
        all.registry_ids.extend(raw.registry_ids);
    }
    Ok(all)
}

/// Reads the schema and keeps the entries whose version range holds `protocol`.
///
/// # Errors
///
/// Fails on a file that cannot be read or parsed.
pub fn load(dir: &Path, protocol: u32) -> Result<Schema> {
    let types = load_types(read_types(dir)?, protocol)?;
    let mut packets = Vec::new();
    for state in STATES {
        for path in topic_files(dir, state) {
            let raw: RawStateFile = toml::from_str(&fs::read_to_string(&path)?)
                .with_context(|| path.display().to_string())?;
            if raw.state != state {
                bail!("{} declares state {:?}", path.display(), raw.state);
            }
            for p in raw
                .packets
                .into_iter()
                .filter(|p| in_range(p.versions, protocol))
            {
                packets.push(load_packet(state, p)?);
            }
        }
    }
    let order = |p: &Packet| {
        (
            STATES.iter().position(|s| *s == p.state),
            p.direction.clone(),
            p.id,
        )
    };
    packets.sort_by_key(order);
    Ok(Schema { types, packets })
}

fn load_types(raw: RawTypes, protocol: u32) -> Result<Vec<TypeDef>> {
    let mut types = Vec::new();
    for r in raw
        .registry_ids
        .into_iter()
        .filter(|r| in_range(r.versions, protocol))
    {
        types.push(TypeDef::RegistryId {
            name: r.name,
            registry: r.registry,
        });
    }
    for e in raw
        .enums
        .into_iter()
        .filter(|e| in_range(e.versions, protocol))
    {
        types.push(TypeDef::Enum {
            repr: Ty::parse(&e.repr)?,
            name: e.name,
            doc: e.doc,
            values: e.values,
        });
    }
    for s in raw
        .structs
        .into_iter()
        .filter(|s| in_range(s.versions, protocol))
    {
        let f = fields(s.fields).with_context(|| format!("struct {}", s.name))?;
        types.push(TypeDef::Struct {
            name: s.name,
            doc: s.doc,
            fields: f,
        });
    }
    for u in raw
        .unions
        .into_iter()
        .filter(|u| in_range(u.versions, protocol))
    {
        let name = u.name.clone();
        types.push(load_union(u).with_context(|| format!("union {name}"))?);
    }
    Ok(types)
}

fn load_union(u: RawUnion) -> Result<TypeDef> {
    let variants = u
        .variants
        .into_iter()
        .map(|v| {
            Ok(Variant {
                name: v.name,
                id: v.id,
                doc: v.doc,
                fields: fields(v.fields)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    // ponytail: union variants decode into a struct literal; support
    // `flags` there when a union needs it.
    if variants
        .iter()
        .any(|v| v.fields.iter().any(|f| matches!(f.ty, Ty::Flags(_))))
    {
        bail!(
            "union {}: `flags` is not supported in union variants yet",
            u.name
        );
    }
    let fallback = match u.fallback {
        Some(f) => Some(Fallback {
            name: f.name,
            tag_field: f.tag_field,
            doc: f.doc,
            fields: fields(f.fields)?,
        }),
        None => None,
    };
    Ok(TypeDef::Union {
        name: u.name,
        doc: u.doc,
        tag: Ty::parse(&u.tag)?,
        variants,
        fallback,
    })
}

fn load_packet(state: &str, p: RawPacket) -> Result<Packet> {
    if p.direction != "clientbound" && p.direction != "serverbound" {
        bail!(
            "packet {}: direction must be clientbound or serverbound",
            p.name
        );
    }
    let f =
        fields(p.fields).with_context(|| format!("packet {state}/{}/{}", p.direction, p.name))?;
    Ok(Packet {
        name: p.name,
        state: state.to_owned(),
        direction: p.direction,
        id: p.id,
        doc: p.doc,
        fields: f,
    })
}
