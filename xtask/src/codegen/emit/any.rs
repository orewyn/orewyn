//! The `Any` enum of every packet of one state and direction.

use std::fmt::Write as _;

use super::camel;
use crate::codegen::schema::Packet;

pub(super) fn emit_any(out: &mut String, state: &str, dir: &str, packets: &[&Packet]) {
    let _ = writeln!(
        out,
        "/// Any {dir} packet of the `{state}` state.\n#[derive(Debug, Clone, PartialEq)]\n#[non_exhaustive]\npub enum Any {{"
    );
    for p in packets {
        let n = camel(&p.name);
        let _ = writeln!(out, "/// `{}`\n{n}({n}),", p.name);
    }
    out.push_str("}\n\nimpl Any {\n");
    emit_decode(out, state, dir, packets);
    let arms = |f: &dyn Fn(&Packet) -> String| -> String {
        if packets.is_empty() {
            "match *self {}".to_owned()
        } else {
            format!(
                "match self {{ {} }}",
                packets.iter().map(|p| f(p)).collect::<Vec<_>>().join("\n")
            )
        }
    };
    let _ = writeln!(
        out,
        "/// The packet ID.\n#[must_use]\npub const fn id(&self) -> i32 {{ {} }}\n",
        arms(&|p| format!("Self::{}(_) => {:#04x},", camel(&p.name), p.id))
    );
    let _ = writeln!(
        out,
        "/// The vanilla name.\n#[must_use]\npub const fn name(&self) -> &'static str {{ {} }}\n",
        arms(&|p| format!("Self::{}(_) => \"{}\",", camel(&p.name), p.name))
    );
    let out_param = if packets.is_empty() { "_out" } else { "out" };
    let _ = writeln!(
        out,
        "/// Writes the packet body (without the ID).\npub fn encode_body(&self, {out_param}: &mut Vec<u8>) {{ {} }}\n",
        arms(&|p| format!("Self::{}(p) => p.encode(out),", camel(&p.name)))
    );
    if !packets.is_empty() {
        let s: Vec<String> = packets
            .iter()
            .map(|p| {
                format!(
                    "{0}::strategy().prop_map(Self::{0}).boxed()",
                    camel(&p.name)
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "/// A proptest strategy for any packet of this state and direction.\n#[cfg(feature = \"proptest\")]\npub fn strategy() -> BoxedStrategy<Self> {{ proptest::strategy::Union::new(vec![{}]).boxed() }}\n",
            s.join(", ")
        );
    }
    out.push_str("}\n\n");
    for p in packets {
        let n = camel(&p.name);
        let _ = writeln!(
            out,
            "impl From<{n}> for Any {{\n    fn from(p: {n}) -> Self {{\n        Self::{n}(p)\n    }}\n}}\n"
        );
    }
}

fn emit_decode(out: &mut String, state: &str, dir: &str, packets: &[&Packet]) {
    let _ = writeln!(
        out,
        "/// Decodes the body of the packet with this ID. The body must be used up.\n///\n/// # Errors\n///\n/// Fails if no packet has this ID or the body is not valid.\npub fn decode(id: i32, body: &[u8]) -> DecodeResult<Self> {{"
    );
    let unknown = format!(
        "Err(DecodeError::new(DecodeErrorKind::UnknownPacket {{ state: \"{state}\", direction: \"{dir}\", id }}))"
    );
    if packets.is_empty() {
        let _ = writeln!(out, "let _ = body;\n{unknown}\n}}\n");
    } else {
        out.push_str("match id {\n");
        for p in packets {
            let _ = writeln!(
                out,
                "{:#04x} => decode_exact(body).map(Self::{}).map_err(|e| e.within(\"{}\")),",
                p.id,
                camel(&p.name),
                p.name
            );
        }
        let _ = writeln!(out, "_ => {unknown},\n}}\n}}\n");
    }
}
