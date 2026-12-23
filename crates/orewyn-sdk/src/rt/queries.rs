//! Keeps the rows of the queries between calls: the host sends a column
//! only when it changed.

use alloc::vec::Vec;
use core::mem::take;

use crate::ctx::{Ctx, QueryData};
use crate::world::orewyn::plugin::types as t;

pub(super) fn update(ctx: &mut Ctx, fresh: Vec<t::QueryResult>) {
    let mut old = take(&mut ctx.queries);
    for q in fresh {
        let prev = old.iter_mut().find(|o| o.name == q.query);
        let (handles, mut prev_columns) = match prev {
            Some(p) => (
                if q.handles_unchanged {
                    take(&mut p.handles)
                } else {
                    q.handles
                },
                take(&mut p.columns),
            ),
            None => (q.handles, Vec::new()),
        };
        let columns = q
            .columns
            .into_iter()
            .map(|c| {
                let kept = prev_columns.iter_mut().find(|(n, _)| *n == c.component);
                let data = match kept {
                    Some((_, bytes)) if c.unchanged => take(bytes),
                    _ => c.data,
                };
                (c.component, data)
            })
            .collect();
        ctx.queries.push(QueryData {
            name: q.query,
            rows: q.rows as usize,
            handles,
            columns,
        });
    }
}
