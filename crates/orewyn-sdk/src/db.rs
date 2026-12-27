//! The shared database of the cluster: `SQLite`, `MySQL` or `PostgreSQL`, as the
//! instance is configured. Needs the permission `host:database/use` and a
//! world-aware plugin world.
//!
//! A call does not wait. It returns a [`Ticket`], and the reply arrives in a
//! later tick at `#[orewyn::database]`. The requests of a plugin run one after
//! another, so what is sent after [`crate::Ctx::migrate`] sees the tables.
//!
//! `?` marks a parameter and `{{name}}` is your table `name`: the instance
//! gives each plugin its own prefix or schema.
//!
//! ```
//! use orewyn::db::{Migration, Statement, Value};
//! use orewyn::prelude::*;
//!
//! const WALLETS: &str = "CREATE TABLE {{wallets}} (name VARCHAR(16) PRIMARY KEY, coins BIGINT NOT NULL)";
//!
//! let migrations = [Migration::new(1, "wallets", WALLETS)];
//! let pay = Statement::new(
//!     "UPDATE {{wallets}} SET coins = coins - ? WHERE name = ? AND coins >= ?",
//!     &[Value::Int(5), Value::Text("ann".into()), Value::Int(5)],
//! )
//! .expect(1);
//! # let _ = (migrations, pay);
//! ```

use alloc::vec::Vec;

use crate::error::Error;

pub use orewyn_shared::world::db::{Migration, Output, Sql, Statement, Value};

/// The name of the sender of a database reply among the host messages.
pub(crate) const SENDER: &str = "host:database";

/// The number of a request, to match it with its reply. Numbers count from 1
/// in each copy, and again after a reload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ticket(pub u64);

/// The answer to one request.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    /// The request that this answers.
    pub ticket: Ticket,
    /// One [`Output`] for each statement. For a migration, there is one, whose
    /// `affected` counts the migrations applied now.
    pub result: Result<Vec<Output>, Error>,
}

/// The reply that a message from [`SENDER`] holds.
pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Reply {
    let result = match orewyn_shared::world::db::decode::<orewyn_shared::world::db::Reply>(bytes) {
        Some(answer) => answer.map_err(Error::from),
        None => Err(Error::new("the database reply is not valid")),
    };
    Reply {
        ticket: Ticket(ticket),
        result,
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use orewyn_shared::world::db::{Request, encode};

    use super::{Migration, Statement, Ticket, Value};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::database::query;

    fn submit(request: &Request) -> Result<Ticket, Error> {
        Ok(Ticket(query::submit(&encode(request))?))
    }

    impl Ctx {
        /// Brings your tables up to date: pass every migration you have,
        /// usually from `start`. The instance applies the new ones, once for
        /// all instances that share the database.
        ///
        /// # Errors
        ///
        /// When too many requests wait, or the permission is missing.
        pub fn migrate(&mut self, migrations: &[Migration]) -> Result<Ticket, Error> {
            submit(&Request::Migrate(migrations.to_vec()))
        }

        /// Runs one statement.
        ///
        /// # Errors
        ///
        /// As [`Ctx::migrate`].
        pub fn execute(&mut self, sql: &str, params: &[Value]) -> Result<Ticket, Error> {
            self.transaction(Vec::from([Statement::new(sql, params)]))
        }

        /// Runs the statements in one transaction: all of them or none.
        ///
        /// # Errors
        ///
        /// As [`Ctx::migrate`].
        pub fn transaction(&mut self, statements: Vec<Statement>) -> Result<Ticket, Error> {
            submit(&Request::Batch(statements))
        }
    }
}
