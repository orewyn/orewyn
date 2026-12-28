//! The maps that plugins make (`host:maps`).

use std::sync::Arc;

use super::share::Limit;
use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::maps::{MapAsk, MapEdit, MapShelf, fits};
use crate::model::map::{MAX_SCALE, MapData, MapPatch, Marker};
use orewyn_contracts::contracts::Handle;
use orewyn_model::wire::{Nbt, encode_to_vec};
use orewyn_shared::world::maps::{Cursor, MapInfo};

/// The most maps that one plugin makes in one tick. Each takes 16 KiB until the instance
/// stops.
const MAX_MADE: usize = 64;
/// The most changes of maps that one plugin asks for in one tick.
const MAX_CHANGES: usize = 512;
/// The most cursors in one list.
const MAX_CURSORS: usize = 256;
/// The most bytes of a cursor's name.
const MAX_NAME: usize = 256;

impl Worlds {
    /// Sets where the maps of the save are kept.
    pub(crate) fn set_maps(&self, maps: Option<Arc<MapShelf>>) {
        self.maps.set(maps);
    }

    /// Makes a blank map of the cell of `scale` that holds the block `at`, and returns its
    /// number.
    ///
    /// # Errors
    ///
    /// A stale world handle, a scale over [`MAX_SCALE`], a plugin that made [`MAX_MADE`]
    /// maps in this tick, an instance that keeps no maps, or a save that does not take it.
    pub fn create_map(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: [i32; 2],
        scale: u8,
    ) -> Result<i32, String> {
        let world = self.known(world)?;
        if scale > MAX_SCALE {
            return Err(format!("a scale is 0 to {MAX_SCALE}"));
        }
        let maps = self.shelf()?;
        {
            let mut q = self.queue.lock().map_err(|_| lock_err())?;
            if q.share.used(by.plugin, Limit::Maps).0 >= MAX_MADE {
                return Err(format!(
                    "a plugin makes at most {MAX_MADE} maps in one tick"
                ));
            }
            q.share.record(by.plugin, Limit::Maps, 1, 0);
        }
        let made = maps.create(MapData::fresh(&world, at, scale));
        made.ok_or_else(|| "the map was not saved".to_owned())
    }

    /// Asks to draw on a map, into its drawing or over it for one player.
    ///
    /// # Errors
    ///
    /// No such map, a locked map drawn for everyone, pixels that do not fit, a stale
    /// player handle or a plugin that changed maps [`MAX_CHANGES`] times in this tick.
    pub fn draw_map(
        &self,
        by: &Sender<'_>,
        viewer: Option<Handle>,
        id: i32,
        [x, z, width]: [u8; 3],
        colors: Vec<u8>,
    ) -> Result<(), String> {
        let viewer = viewer.map(|v| self.player(v)).transpose()?;
        let map = self.map(id)?;
        if viewer.is_none() && map.locked {
            return Err("the map is locked".to_owned());
        }
        let rows = colors.len().checked_div(width.into()).unwrap_or(0);
        let patch = MapPatch {
            x,
            z,
            width,
            height: u8::try_from(rows).unwrap_or(0),
            colors,
        };
        if !fits(&patch) {
            return Err("the pixels do not fit the map".to_owned());
        }
        self.push_map(by, id, MapEdit::Draw { viewer, patch })
    }

    /// Asks to put this plugin's cursors on a map.
    ///
    /// # Errors
    ///
    /// No such map, too many cursors, a cursor of an unknown type or out of range, a stale
    /// player handle or a plugin that changed maps [`MAX_CHANGES`] times in this tick.
    pub fn map_cursors(
        &self,
        by: &Sender<'_>,
        viewer: Option<Handle>,
        id: i32,
        cursors: Vec<Cursor>,
    ) -> Result<(), String> {
        let viewer = viewer.map(|v| self.player(v)).transpose()?;
        self.map(id)?;
        if cursors.len() > MAX_CURSORS {
            return Err(format!("a map takes at most {MAX_CURSORS} cursors"));
        }
        let types = self.shelf()?;
        let cursors = cursors
            .into_iter()
            .map(|c| marker(&types, c))
            .collect::<Result<_, _>>()?;
        self.push_map(by, id, MapEdit::Cursors { viewer, cursors })
    }

    /// Asks to set whether a map marks players and frames.
    ///
    /// # Errors
    ///
    /// No such map, or a plugin that changed maps [`MAX_CHANGES`] times in this tick.
    pub fn map_tracking(&self, by: &Sender<'_>, id: i32, tracking: bool) -> Result<(), String> {
        self.map(id)?;
        self.push_map(by, id, MapEdit::Tracking(tracking))
    }

    /// What a plugin reads about a map, `None` for a number that no map has.
    ///
    /// # Errors
    ///
    /// An instance that keeps no maps.
    pub fn map_info(&self, id: i32) -> Result<Option<MapInfo>, String> {
        let map = self.shelf()?.get(id);
        Ok(map.map(|map| MapInfo {
            world: map.dimension.clone(),
            x: map.center[0],
            z: map.center[1],
            scale: map.scale,
            locked: map.locked,
            tracking: map.tracking,
        }))
    }

    fn shelf(&self) -> Result<Arc<MapShelf>, String> {
        let maps = self.maps.read().map_err(|_| lock_err())?;
        maps.as_ref()
            .clone()
            .ok_or_else(|| "this instance keeps no maps".to_owned())
    }

    fn map(&self, id: i32) -> Result<Arc<MapData>, String> {
        self.shelf()?.get(id).ok_or_else(|| format!("no map {id}"))
    }

    fn push_map(&self, by: &Sender<'_>, id: i32, edit: MapEdit) -> Result<(), String> {
        {
            let mut q = self.queue.lock().map_err(|_| lock_err())?;
            if q.share.used(by.plugin, Limit::MapChanges).0 >= MAX_CHANGES {
                return Err(format!(
                    "a plugin changes maps at most {MAX_CHANGES} times in one tick"
                ));
            }
            q.share.record(by.plugin, Limit::MapChanges, 1, 0);
        }
        let plugin = by.plugin.to_owned();
        self.push(by, Op::Map(MapAsk { plugin, id, edit }))
    }
}

/// The marker of a plugin's cursor.
fn marker(shelf: &MapShelf, cursor: Cursor) -> Result<Marker, String> {
    let Some(&kind) = shelf.rules.markers.get(&cursor.kind) else {
        return Err(format!("no cursor type `{}`", cursor.kind));
    };
    let at = |v: i32| i8::try_from(v).map_err(|_| "a cursor is -128 to 127".to_owned());
    let rotation = i8::try_from(cursor.rotation).ok().filter(|r| *r < 16);
    if cursor.name.as_ref().is_some_and(|n| n.len() > MAX_NAME) {
        return Err(format!("a cursor's name has at most {MAX_NAME} bytes"));
    }
    Ok(Marker {
        kind,
        x: at(cursor.x)?,
        z: at(cursor.z)?,
        rotation: rotation.ok_or("a rotation is 0 to 15")?,
        name: cursor.name.map(|n| encode_to_vec(&Nbt::String(n))),
    })
}
