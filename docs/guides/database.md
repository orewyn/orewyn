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

## Where the tables of a plugin live

Each plugin has a namespace. Without a request, its tables start with its ID: the table `visits` of `acme:shop` is `acme_shop_visits`. A plugin can ask for a prefix, a suffix or a schema of its own in `orewyn.toml`, and the admin can set them instead:

```toml
# orewyn.toml of the plugin
[plugin.permissions]
request = ["host:database/use"]

[plugin.database]
prefix = "shop_"       # or suffix = "_shop", or schema = "shop"
```

```toml
# config of the instance: replaces the plugin's request as a whole
[plugins."acme:shop".database]
schema = "economy"
```

A schema is a PostgreSQL schema, a MySQL database, or for SQLite a file `<schema>.db` beside the main one. The instance creates it, so its database user needs that right. Changing a namespace of a plugin that has data starts it with empty tables; rename the tables yourself first. A namespace keeps names apart. It does not stop a plugin from reading other tables, so approve `host:database/use` only for plugins that you trust with the database.

## In a plugin

The plugin needs a world-aware plugin world (the feature `world-plugin` or `scoped-plugin` of `orewyn-sdk`).

- `ctx.migrate(&[Migration::new(1, "visits", "CREATE TABLE {{visits}} (n BIGINT NOT NULL)")])`, usually in `#[orewyn::start]`. Pass every migration each time. The instance applies the new ones once, however many instances start. Never edit one that has run; add the next version.
- `ctx.execute(sql, &params)` runs one statement, `ctx.transaction(statements)` several, all or none.
- `?` is a parameter and `{{name}}` your table or index `name`.
- Each call returns a `Ticket`. The reply arrives in a later tick at the handler marked `#[orewyn::database]`, with the same ticket. Requests run in the order sent.
- `Statement::expect(rows)` rolls the transaction back unless that many rows change. Use it where two instances can act at once, such as taking coins only while there are enough.
- Write SQL that your databases share, or set the `sqlite`, `mysql` or `postgres` text of a migration where they differ.

The tickets of waiting requests are lost in a hot reload unless the plugin saves them. A reply can hold 10 000 rows or 4 MiB.

[`plugins/test/database`](../../plugins/test/database/src/lib.rs) is a complete plugin.
