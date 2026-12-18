# Installing and uninstalling

Papyrus runs on x86_64 Debian, Ubuntu, RHEL, AlmaLinux and Rocky Linux with systemd,
and needs PostgreSQL 15 or newer, on the same machine or elsewhere.

## Install and update

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo bash
```

The script downloads `SHA256SUMS`, its signature `SHA256SUMS.asc` and the package for
this distribution from the latest release. It checks the signature with `gpgv` against
the Papyrus release key it carries, then the package's checksum, and installs it with
`apt-get` or `dnf`. A missing or bad signature, or no `gpgv` (package `gpgv` on Debian
and Ubuntu, `gnupg2` on RHEL), stops it before anything is installed. Run it again
to update; the configuration, the master key and all data are kept, and PostgreSQL is
not touched. `PAPYRUS_VERSION=X.Y.Z` installs a particular release; releases before
signing began have no `SHA256SUMS.asc` and cannot be installed with the script.

### Verifying a release by hand

The release key is `src/packaging/release-signing-key.asc` in the repository, with
fingerprint `18639B2CB3605C01A3F265AEAED8F8B71DE803B3`; `install.sh` and `uninstall.sh`
carry the same key. Take it from the repository (not from the release you are
checking), compare the fingerprint, and check the release with it:

```sh
gpg --show-keys release-signing-key.asc          # fingerprint as above
gpg --dearmor < release-signing-key.asc > release-key.gpg
gpgv --keyring ./release-key.gpg SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS    # the files you downloaded
```

`gpgv` must print `Good signature from "Papyrus releases (Quartz Systems)"`. If the
key is ever replaced, the change is announced in the release notes and
`CHANGELOG.md`, and the old key's revocation certificate is published.

### The database on a fresh install

On the first install, if `/etc/papyrus/config.toml` has no `database_url`, the script
sets up PostgreSQL on this machine before it installs the package:

1. If no PostgreSQL server is running here, it installs the distribution's
   (`postgresql` on Debian and Ubuntu, `postgresql-server` on RHEL and its rebuilds,
   enabling the `postgresql:16` module stream on RHEL 8 and 9, whose default is older),
   initializes it where needed and starts it. A server older than 15 is refused.
2. It creates a `papyrus` role with a random password and a `papyrus` database owned
   by it, and lets that role sign in with its password over `127.0.0.1` and `::1`
   (three lines at the top of `pg_hba.conf`, marked `# papyrus: added by install.sh`).
   If a `papyrus` database already exists and holds tables, or belongs to another role,
   it stops and installs nothing: that data would belong to another master key.
3. It installs the package, writes `database_url` into the configuration (mode 640,
   readable by the `papyrus` group), runs `papyrus migrate` and
   `systemctl enable --now papyrus`.

The password is written only to `config.toml`; it is never printed. To use a database
elsewhere instead:

```sh
# Papyrus connects to this database, migrates it and starts.
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo PAPYRUS_DATABASE_URL='postgres://papyrus:PASSWORD@db.example.com:5432/papyrus?sslmode=verify-full' bash

# Papyrus is installed only; set database_url yourself, then migrate and start.
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo bash -s -- --external-database
```

With `--external-database` the next steps are:

1. Set `database_url` in `/etc/papyrus/config.toml`.
2. `sudo -u papyrus papyrus migrate`
3. `sudo systemctl enable --now papyrus`

A database on another machine should be reached with `?sslmode=verify-full` at the
end of `database_url`, so the connection is encrypted and the server's certificate
and name are checked; add `&sslrootcert=/etc/papyrus/db-ca.pem` when its certificate
comes from a private CA. With any weaker `sslmode`, or none (PostgreSQL's default is
`prefer`), `papyrus serve` and `papyrus migrate` log an error naming the host at
every start, and start anyway.

Either way, create the first administrator once the database is migrated:

```sh
sudo -u papyrus papyrus admin create --email you@example.com --first-name Ada --last-name Lovelace
```

Then set `public_url` to the address users will open, put a TLS-terminating reverse
proxy in front of `127.0.0.1:8080`, and `sudo systemctl restart papyrus`.

### The reverse proxy

Papyrus learns the client's address from `X-Forwarded-For`, but only on requests
whose TCP peer is in `trusted_proxies` (default `127.0.0.1` and `::1`, a proxy on the
same host). It takes the right-most address in the header that is not itself a
trusted proxy; from any other peer it ignores the header. The sign-in rate limit,
the audit log and the session list all use that address, so the proxy must **set**
the header to the address it received the connection from, not append to one the
client sent:

```nginx
# nginx, in the location that proxies to Papyrus
proxy_set_header X-Forwarded-For $remote_addr;
proxy_set_header Host $host;
proxy_pass http://127.0.0.1:8080;
# Attachments are up to 512 MB; nginx refuses anything over 1 MB by default.
client_max_body_size 520m;
proxy_request_buffering off;
```

```caddyfile
# Caddy 2.5 or newer: reverse_proxy sets X-Forwarded-For from the connection and
# ignores what the client sent, unless the client is in Caddy's own
# trusted_proxies.
papyrus.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

A proxy on another machine (or a chain of them) is listed in `trusted_proxies` in
`/etc/papyrus/config.toml`, as addresses or CIDR ranges, for example
`trusted_proxies = ["10.0.0.5", "fd00::/8"]`, or in `PAPYRUS_TRUSTED_PROXIES`,
comma-separated. List only proxies: whoever is listed can claim any client address.
Without a proxy in front, or with Papyrus reachable directly from clients, set
`trusted_proxies = []`.

Installing `papyrus` with `apt` or `dnf` directly does none of the database setup; it
behaves like `--external-database`.

Back up `/etc/papyrus/master.key`. Without it, stored secrets cannot be decrypted,
and Papyrus refuses to start against a database set up with a different key.

Back up `/var/lib/papyrus/attachments` (under `data_dir`) together with the
database. Attachments' contents are kept there, encrypted with keys stored in the
database: neither backup is any use for attachments without the other. At start,
Papyrus removes files there that no attachment in the database refers to, so
restore the database first.

Keep the host's clock synchronized (NTP, for example `systemd-timesyncd` or
`chrony`). Two-factor codes are valid for 30 seconds, with one step of drift either
side; a clock more than about a minute off rejects every code.

### A user who forgot their password

An administrator or user manager gives them a temporary password from the user's
edit page in Admin / Users. If no administrator can sign in, set one on the server:

```sh
sudo -u papyrus papyrus admin reset-password --email you@example.com
```

It asks for the password twice (the instance's password policy applies), signs the
user out everywhere and writes a `user.password_reset` audit entry. They must choose
their own at the next sign-in, and the temporary one stops working after 7 days.

### A user locked out of two-factor authentication

An administrator can reset another user's two-factor authentication from the user's
edit page in Admin / Users. If no administrator can sign in, reset it on the server:

```sh
sudo -u papyrus papyrus admin reset-mfa --email you@example.com
```

This turns off the user's authenticator and recovery codes, signs them out
everywhere and writes an `mfa.reset` audit entry. They sign in with their password
alone afterwards; if the instance requires two-factor authentication, they set it up
again right away. It needs the database but not the master key.

### Rotating keys

Stored passwords, their one-time-code secrets and notes (and those their saved
versions keep), the keys of attachments, and users' authenticator secrets are
encrypted with keys kept in the database, wrapped in turn by the master
key in `/etc/papyrus/master.key`. `papyrus keys` replaces one of them. Each command
stops if Papyrus is running, does everything in one transaction, checks that what it
wrote opens with the new key before committing, and writes an audit entry (counts
only). Take a database backup first.

```sh
sudo systemctl stop papyrus

# The master key file may have been copied or exposed: make a new one.
sudo -u papyrus papyrus keys rotate-master --new-key-file /etc/papyrus/master.key.new
# Then set master_key_file = "/etc/papyrus/master.key.new" in
# /etc/papyrus/config.toml, back the new file up, and delete the old one.

# Rotate a key that wraps others, if it may be known (a database dump together
# with the master key leaked): auth for authenticator secrets, organizations for
# every organization's key.
sudo -u papyrus papyrus keys rotate-instance --purpose auth
sudo -u papyrus papyrus keys rotate-instance --purpose organizations

# One organization's stored passwords: after someone with access to that data
# leaves, or on a schedule. By id or short id.
sudo -u papyrus papyrus keys rotate-organization --organization 100000042

sudo systemctl start papyrus
```

`rotate-master` creates the new file with mode 0600 and never overwrites an existing
one. The old key no longer opens anything afterwards, so Papyrus will not start until
`master_key_file` points at the new file. Rotation does not re-encrypt backups made
before it: they still need the old key, so keep it with them, or retire them too.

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

It never drops the PostgreSQL role, never uninstalls PostgreSQL, never edits
`pg_hba.conf`, and never touches any database other than the one named in
`database_url`. A PostgreSQL that `install.sh` set up therefore stays installed, with
the `papyrus` role and its `pg_hba.conf` lines; remove them yourself if you no longer
need them. The name must be a plain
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
