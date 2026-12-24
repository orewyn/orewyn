//! `chunk_tickets.dat` of a dimension: a list of `{type, chunk_pos, level, ticks_left}`.

use std::io;
use std::path::PathBuf;

use crate::model::tickets::{SavedTickets, Ticket, TicketKind};
use crate::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::ChunkPos;

use super::{DATA, invalid, read_data, write_data};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;

fn kind_of(entry: &Nbt) -> Option<TicketKind> {
    let Some(Nbt::String(name)) = entry.as_compound()?.get("type") else {
        return None;
    };
    TicketKind::ALL.into_iter().find(|k| k.name() == name)
}

fn ticket(entry: &Nbt) -> Option<Ticket> {
    let kind = kind_of(entry)?;
    let entry = entry.as_compound()?;
    let Some(Nbt::IntArray(at)) = entry.get("chunk_pos") else {
        return None;
    };
    let &[x, z] = at.as_slice() else {
        return None;
    };
    let ticks_left = match entry.get("ticks_left") {
        Some(Nbt::Long(left)) => u64::try_from(*left).unwrap_or(0),
        _ => 0,
    };
    Some(Ticket {
        kind,
        chunk: ChunkPos { x, z },
        ticks_left,
    })
}

fn entry(ticket: &Ticket) -> Nbt {
    let mut out = NbtCompound::new()
        .with("type", Nbt::String(ticket.kind.name().to_owned()))
        .with(
            "chunk_pos",
            Nbt::IntArray(vec![ticket.chunk.x, ticket.chunk.z]),
        )
        .with("level", Nbt::Int(ticket.kind.level().into()));
    if ticket.kind.timeout().is_some() {
        let left = i64::try_from(ticket.ticks_left).unwrap_or(i64::MAX);
        out.insert("ticks_left", Nbt::Long(left));
    }
    Nbt::Compound(out)
}

impl WorldFolder {
    fn tickets_path(&self, dimension: &str) -> Result<PathBuf, AnvilError> {
        Ok(self
            .dimension_dir(dimension)?
            .join(DATA)
            .join("chunk_tickets.dat"))
    }

    /// The entries of the file, of every type.
    fn ticket_entries(&self, dimension: &str) -> Result<Vec<Nbt>, AnvilError> {
        let path = self.tickets_path(dimension)?;
        match read_data(&path)?.as_ref().and_then(|d| d.get("tickets")) {
            None => Ok(Vec::new()),
            Some(Nbt::List(list)) => Ok(list.items().to_vec()),
            Some(_) => Err(invalid(&path, "tickets")),
        }
    }

    /// The forced and portal tickets of a dimension.
    ///
    /// # Errors
    ///
    /// Fails if the ID or the file is not valid.
    pub fn read_tickets(&self, dimension: &str) -> Result<Vec<Ticket>, AnvilError> {
        let entries = self.ticket_entries(dimension)?;
        Ok(entries.iter().filter_map(ticket).collect())
    }

    /// Writes the forced and portal tickets of a dimension. Entries of other types stay.
    ///
    /// # Errors
    ///
    /// Fails if the ID is not valid or the file cannot be read or written.
    pub fn write_tickets(
        &self,
        dimension: &str,
        tickets: &[Ticket],
        data_version: i32,
    ) -> Result<(), AnvilError> {
        let path = self.tickets_path(dimension)?;
        let mut entries = self.ticket_entries(dimension)?;
        entries.retain(|e| kind_of(e).is_none());
        entries.extend(tickets.iter().map(entry));
        let list = NbtList::new(entries).map_err(|_| invalid(&path, "tickets"))?;
        write_data(&path, data_version, vec![("tickets", Nbt::List(list))])
    }
}

/// The tickets of one dimension of a save, as a running instance keeps them.
#[derive(Debug, Clone)]
pub struct AnvilTickets {
    /// The save.
    pub folder: PathBuf,
    /// The dimension, such as `minecraft:overworld`.
    pub dimension: String,
    /// The save is never written.
    pub read_only: bool,
}

impl SavedTickets for AnvilTickets {
    fn read(&self) -> io::Result<Vec<Ticket>> {
        let folder = WorldFolder::new(&self.folder);
        folder
            .read_tickets(&self.dimension)
            .map_err(io::Error::other)
    }

    fn write(&self, tickets: &[Ticket]) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        let version = i32::try_from(crate::vanilla::progress::DATA_VERSION).unwrap_or(i32::MAX);
        WorldFolder::new(&self.folder)
            .write_tickets(&self.dimension, tickets, version)
            .map_err(io::Error::other)
    }
}
