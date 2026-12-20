//! What each field is before any decision.

use loam_model::Text;

use crate::events::resolve::Defaults;
use crate::events::state::Core;
use crate::events::wire::{Body, Datum};

/// The defaults of an event: the edge's server list entry for a ping, an
/// empty text for each tab list field.
pub(super) fn of(core: &Core) -> Defaults {
    let mut d = Defaults::default();
    match &core.body {
        Body::Ping(r) => {
            let v = &r.defaults;
            d.one.insert("motd".to_owned(), Datum::Text(v.motd.clone()));
            d.one.insert(
                "version-name".to_owned(),
                Datum::Str(v.version_name.clone()),
            );
            d.one
                .insert("protocol".to_owned(), Datum::Int(i64::from(v.protocol)));
            d.one
                .insert("online".to_owned(), Datum::Int(i64::from(v.online)));
            d.one.insert("max".to_owned(), Datum::Int(i64::from(v.max)));
            if let Some(png) = &v.favicon {
                d.one
                    .insert("favicon".to_owned(), Datum::Bytes(png.clone()));
            }
            d.many.insert(
                "sample".to_owned(),
                v.sample.iter().cloned().map(Datum::Entry).collect(),
            );
        }
        Body::Join(_) => {
            for f in ["tab-header", "tab-footer"] {
                d.one.insert(f.to_owned(), Datum::Text(Text::default()));
            }
        }
        _ => {}
    }
    d
}
