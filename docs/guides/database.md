# The shared database

Plugins keep data that lasts, and that several instances share, in one database: SQLite, MySQL, MariaDB or PostgreSQL ([design](../design/database.md)).

## Set up

```toml
[database]
url = "sqlite:orewyn.db"                          # the default
# url = "postgres://orewyn:secret@db.example/orewyn"
# url-env = "OREWYN_DATABASE_URL"                 # keeps the password out of the file
```

- Every instance of a cluster uses the same URL. Instances on different machines need MySQL, MariaDB or PostgreSQL: a SQLite file cannot be shared over a network.
- Nothing connects until a plugin asks for the database.
- For MySQL, MariaDB and PostgreSQL the instance makes a folder `orewyn-db-…` in the temporary directory (`TMPDIR`, or `/tmp`), so that directory must be writable.
- A MySQL, MariaDB or PostgreSQL server on another machine needs a TLS mode that verifies it: `sslmode=verify-full` in a PostgreSQL URL, `ssl-mode=VERIFY_IDENTITY` in a MySQL or MariaDB URL. `verify-ca` and `VERIFY_CA` check the certificate authority but not the host name. The default modes verify nothing, and the instance logs a warning at start.

## Where the tables of a plugin live

Each plugin has a namespace. Without a request, its tables start with its ID: the table `visits` of `acme:shop` is `acme_shop_visits`. A plugin can ask for a prefix or a suffix of its own in `orewyn.toml`. The admin can set them instead, and only the admin can set a schema:

```toml
# orewyn.toml of the plugin
[plugin.permissions]
request = ["host:database/use"]

[plugin.database]
prefix = "shop_"       # or suffix = "_shop"
```

```toml
# config of the instance: replaces the plugin's request as a whole
[plugins."acme:shop".database]
schema = "economy"
```

A plugin whose manifest asks for a `schema` does not load until the config sets its namespace; the error names the line to add ([ADR-0624](../adr/ADR-0624-only-the-config-sets-a-schema.md)).

A schema is a PostgreSQL schema, a MySQL database, or for SQLite a file `<schema>.db` beside the main one. The instance creates it, so its database user needs that right. Changing a namespace of a plugin that has data starts it with empty tables; rename the tables yourself first. A namespace keeps names apart. It does not stop a plugin from reading or writing other tables, so approve `host:database/use` only for plugins that you trust with the database.

## Rights of the database user

A plugin's SQL runs with the rights of the user in the URL. On SQLite the host refuses the statements that reach another file ([ADR-0524](../adr/ADR-0524-plugin-sql-names-no-file.md)). MySQL and PostgreSQL text is passed on as it is, so give that user rights on its own database or schemas only:

- MySQL and MariaDB: no `FILE` privilege and no administrator account. `FILE` lets `LOAD DATA INFILE`, `SELECT ... INTO OUTFILE` and `LOAD_FILE()` read and write files of the database server.
- PostgreSQL: not a superuser, and no member of `pg_read_server_files`, `pg_write_server_files` or `pg_execute_server_program`. Those let `COPY` to or from a file or program, `pg_read_file` and `lo_import` reach the database server.

## In a plugin

The plugin needs a world-aware plugin world (the feature `world-plugin` or `stateful-world-plugin` of `orewyn-sdk`).

- `ctx.migrate(&[Migration::new(1, "visits", "CREATE TABLE {{visits}} (n BIGINT NOT NULL)")])`, usually in `#[orewyn::start]`. Pass every migration each time. The instance applies the new ones once, however many instances start. Never edit one that has run; add the next version.
- `ctx.execute(sql, &params)` runs one statement, `ctx.transaction(statements)` several, all or none.
- `?` is a parameter and `{{name}}` your table or index `name`.
- On SQLite, `ATTACH`, `DETACH`, `VACUUM`, `PRAGMA` and `load_extension` are refused, and so are `$`, `@`, `:` and `#` variables. Quote a table or column that has one of these words as its name.
- Each call returns a `Ticket`. The reply arrives in a later tick at the handler marked `#[orewyn::database]`, with the same ticket. Requests run in the order sent.
- `Statement::expect(rows)` rolls the transaction back unless that many rows change. Use it where two instances can act at once, such as taking coins only while there are enough.
- Write SQL that your databases share, or set the `sqlite`, `mysql` or `postgres` text of a migration where they differ.

The tickets of waiting requests are lost in a hot reload unless the plugin saves them. A reply can hold 10 000 rows or 4 MiB. On SQLite no text, bytes or stored row can be over 4 MiB, written or read, and no table, result, `INSERT` or `UPDATE` can have more than 64 columns. A statement that takes longer than the timeout ends on the database too. On PostgreSQL a row or other message of the server over 5 MiB fails the request before Orewyn holds it. On MySQL and MariaDB so does more than 6 MiB for one statement or migration, all its rows together. Orewyn then opens a new connection.

[`test/plugins/database`](../../test/plugins/database/src/lib.rs) is a complete plugin.
