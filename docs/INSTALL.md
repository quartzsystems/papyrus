# Installing and uninstalling

Papyrus runs on x86_64 Debian, Ubuntu, RHEL, AlmaLinux and Rocky Linux with systemd,
and needs PostgreSQL 15 or newer, on the same machine or elsewhere.

## Install and update

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo bash
```

The script downloads `SHA256SUMS` and the package for this distribution from the latest
release, verifies the checksum, and installs it with `apt-get` or `dnf`. Run it again
to update; the configuration, the master key and all data are kept.
`PAPYRUS_VERSION=X.Y.Z` installs a particular release.

After the first install:

1. Set `database_url` in `/etc/papyrus/config.toml`.
2. `sudo -u papyrus papyrus migrate`
3. `sudo -u papyrus papyrus admin create --email you@example.com --first-name Ada --last-name Lovelace`
4. `sudo systemctl enable --now papyrus`

Back up `/etc/papyrus/master.key`. Without it, stored secrets cannot be decrypted.

## Uninstall

### Keep the data (default)

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash
```

Stops and disables `papyrus.service` and removes the package. It keeps:

- `/etc/papyrus/config.toml` and `/etc/papyrus/master.key`
- `/var/lib/papyrus`
- the `papyrus` system user and group
- the database

Installing again brings everything back as it was. If Papyrus is not installed, the
script says so and exits successfully.

### Delete everything

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash -s -- --delete-data
```

This cannot be undone. The script first lists what it will delete, naming the database
and its host (never the password), and asks you to type `delete`. It reads the answer
from the terminal even when piped from `curl`. Without a terminal it refuses unless
`--yes` is given. Then, in order:

1. It stops and disables the service.
2. It drops the database while the package and configuration are still present.
   - `papyrus db drop --yes` connects to the `postgres` maintenance database with the
     configured credentials and runs `DROP DATABASE "<name>" WITH (FORCE)`. This
     works when the configured role owns the database.
   - If that role may not drop it and the server is on this machine (`localhost`, a
     loopback address or a socket), the script runs the same statement as the
     `postgres` OS user through `runuser -u postgres -- psql`.
   - Otherwise, if the database is reachable, `papyrus db wipe --yes` drops every
     object Papyrus created. The data is gone, but the empty database remains, and the
     summary says that a PostgreSQL superuser has to drop it.

   If the database cannot be reached, the script stops here and removes nothing.
3. It purges the package.
4. It deletes `/etc/papyrus` (including `master.key`) and `/var/lib/papyrus`.
5. It removes the `papyrus` system user and group.

It ends with a summary of what was removed.

It never drops the PostgreSQL role, never uninstalls PostgreSQL, and never touches any
database other than the one named in `database_url`. The name must be a plain
identifier, and `postgres`, `template0` and `template1` are refused.

| Flag | Meaning |
|---|---|
| `--delete-data` | Delete the data as described above |
| `--yes` | Do not ask for confirmation |
| `--skip-database` | With `--delete-data`: delete only the local files and leave the database, which keeps its data (for a database that cannot be reached) |
| `--help` | Usage |

### `papyrus db`

The uninstaller uses these commands. Both destructive commands refuse to run without
`--yes` or while `papyrus.service` is active.

| Command | Does |
|---|---|
| `papyrus db info` | Prints the configured database's name, host, port and role as `key=value` lines |
| `papyrus db drop --yes` | Drops the configured database |
| `papyrus db wipe --yes` | Drops every object in the database's `public` schema in one transaction, leaving it empty |

Exit codes: `0` done, `1` other failure, `2` refused (no `--yes`, or a protected or
invalid name), `3` permission denied, `4` unreachable, `5` the service is running.
