//! Structures: where vanilla puts them and what jigsaw structures are made of
//! ([worlds](../../../../docs/design/worlds.md), milestone 0.1.5), and the interface through
//! which the feature step places their blocks ([`piece`]).

pub mod coded;
mod data;
mod geom;
mod jigsaw;
mod json;
mod library;
pub mod piece;
mod placement;
mod pool;
mod template;
mod turn;

pub use geom::{BBox, Direction, Mirror, Pos, Rotation};
pub use jigsaw::Piece;
pub(crate) use jigsaw::{Ground, from_block};
pub use library::Library;
pub use piece::Site;
pub(crate) use placement::large_feature_random;

pub use pool::{Element, ElementKind};

/// Reads `text` as a template pool and as a template of a data pack.
#[cfg(any(test, feature = "bench"))]
pub(crate) fn read_text(text: &str) {
    if let Ok(json) = serde_json::from_str(text) {
        let _ = pool::parse_pool(&json, "a");
        let _ = template::Template::parse(&json, "a");
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn any_pool_or_template_is_read_or_refused(
            text in any::<String>(),
            key in "elements|fallback|size|palette|blocks",
            value in r#"-?[0-9]{1,19}|"[a-z_:]{0,30}"|\[\]|\{\}|\[\{\}\]|\[-1,0,99999\]|null"#,
        ) {
            super::read_text(&text);
            super::read_text(&format!(r#"{{"{key}":{value}}}"#));
        }
    }
}
