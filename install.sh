#!/usr/bin/env bash
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# Installs Papyrus, or updates an existing installation in place. All data,
# configuration and the master key are kept.
#
#   curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo bash
#
# A fresh install with no database configured also sets up a local
# PostgreSQL: it installs the distribution's server (15 or newer) if needed,
# creates a "papyrus" role with a random password and a "papyrus" database,
# writes database_url, migrates and starts the service. Updates and re-runs
# never touch PostgreSQL.
#
# Options:
#   --external-database         do not set up a local PostgreSQL; configure
#                               database_url yourself (or set PAPYRUS_DATABASE_URL)
#   --help                      show this help
#
# Environment:
#   PAPYRUS_DATABASE_URL=URL    on a fresh install, use this database instead of
#                               a local one (sudo PAPYRUS_DATABASE_URL=... bash)
#   PAPYRUS_VERSION=X.Y.Z       install this release instead of the latest
#   PAPYRUS_ALLOW_DOWNGRADE=1   allow installing an older version
#   PAPYRUS_RELEASE_BASE=URL    download from URL instead of GitHub (tests)
#   PAPYRUS_INSECURE_SKIP_SIGNATURE=1
#                               together with PAPYRUS_RELEASE_BASE only: do not
#                               check the signature (locally built packages)
#
# SHA256SUMS must carry a valid signature (SHA256SUMS.asc) by the release
# signing key below, checked with gpgv, before any checksum in it is read.
#
# The package itself holds all install and upgrade logic, so apt and dnf used
# directly behave the same; this script adds the download, the signature and
# checksum checks and the first-time database setup.

set -euo pipefail

REPO="quartzsystems/papyrus"
CONFIG=/etc/papyrus/config.toml
DB_NAME=papyrus
DB_ROLE=papyrus
MIN_PG_MAJOR=15

say() { printf 'papyrus-install: %s\n' "$*"; }
die() {
  printf 'papyrus-install: error: %s\n' "$*" >&2
  exit 1
}

# The release signing key, the same as src/packaging/release-signing-key.asc
# (ci/package.sh fails if they differ). See docs/INSTALL.md to verify a
# release by hand.
release_key() {
  cat <<'EOF'
-----BEGIN PGP PUBLIC KEY BLOCK-----

mDMEayWsCRYJKwYBBAHaRw8BAQdApPUVMO8H2WJOzrEuV2sEZNbqWjXr5eWxs0NP
vftHi9O0IVBhcHlydXMgcmVsZWFzZXMgKFF1YXJ0eiBTeXN0ZW1zKYiTBBMWCgA7
FiEEGGObLLNgXAGj8mWurtj4tx3oA7MFAmslrAkCGwMFCwkIBwICIgIGFQoJCAsC
BBYCAwECHgcCF4AACgkQrtj4tx3oA7PVWAEAxGIVfBDMpoenV6Q15D++csQ1+k3i
JbsQ8HGddkpYPF8A/0gS6bzZxXNYUISpQdfOtgG7jaCFogPihiDlyz9lYs4C
=lzK6
-----END PGP PUBLIC KEY BLOCK-----
EOF
}

# Downloads URL to FILE with curl or wget.
fetch() {
  local url="$1" out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o "$out" "$url"
  else
    wget -q -O "$out" "$url"
  fi
}

# Prints "deb" or "rpm" for this distribution, from /etc/os-release.
package_family() {
  [ -r /etc/os-release ] || die "cannot read /etc/os-release to identify the distribution"
  local ID="" ID_LIKE="" word
  # shellcheck disable=SC1091
  . /etc/os-release
  for word in $ID $ID_LIKE; do
    case "$word" in
      debian | ubuntu) echo deb; return ;;
      rhel | centos | fedora | rocky | almalinux) echo rpm; return ;;
    esac
  done
  die "unsupported distribution '$ID' (ID_LIKE='$ID_LIKE'); Papyrus supports Debian- and RHEL-family systems"
}

# The gpgv program, or nothing.
find_gpgv() {
  local name
  for name in gpgv gpgv2; do
    if command -v "$name" >/dev/null 2>&1; then
      command -v "$name"
      return
    fi
  done
}

# Writes the binary form of the ASCII-armored key on stdin to stdout, so no
# gpg is needed, only gpgv.
dearmor() {
  awk '
    /^-----BEGIN / { header = 1; next }
    /^-----END / { exit }
    header && /^$/ { body = 1; next }
    body && !/^=/ { print }
  ' | base64 -d
}

# Verifies DIR/SHA256SUMS against DIR/SHA256SUMS.asc with the release key.
verify_signature() {
  local dir="$1" gpgv="$2"
  install -d -m 700 "$dir/gnupg"
  release_key | dearmor > "$dir/gnupg/release-key.gpg" ||
    die "cannot read the release signing key; nothing was installed"
  "$gpgv" --homedir "$dir/gnupg" --keyring "$dir/gnupg/release-key.gpg" \
    "$dir/SHA256SUMS.asc" "$dir/SHA256SUMS" 2>"$dir/gpgv.log" || {
    cat "$dir/gpgv.log" >&2
    die "SHA256SUMS does not carry a valid signature by the Papyrus release key; nothing was installed"
  }
}

usage() {
  cat <<'EOF'
Usage: install.sh [--external-database] [--help]

Installs Papyrus, or updates it in place. A fresh install with no database
configured also sets up a local PostgreSQL (role and database "papyrus"),
migrates it and starts the service.

  --external-database   do not set up a local PostgreSQL
  --help                show this help

Environment: PAPYRUS_DATABASE_URL (use this database on a fresh install),
PAPYRUS_VERSION, PAPYRUS_ALLOW_DOWNGRADE, PAPYRUS_RELEASE_BASE,
PAPYRUS_INSECURE_SKIP_SIGNATURE (with PAPYRUS_RELEASE_BASE only).

The release is checked against its signature with gpgv before anything is
installed.
EOF
}

# Succeeds if the configuration file sets database_url.
database_configured() {
  [ -f "$CONFIG" ] && grep -Eq '^[[:space:]]*database_url[[:space:]]*=' "$CONFIG"
}

# Writes database_url into the configuration, replacing the commented example.
write_database_url() {
  local url="$1" tmp
  [[ "$url" != *[\"\\]* ]] || die "database URL must not contain quotes or backslashes"
  tmp="$(mktemp "$CONFIG.XXXXXX")"
  awk -v line="database_url = \"$url\"" '
    !done && /^#[[:space:]]*database_url[[:space:]]*=/ { print line; done = 1; next }
    !done && /^\[/ { print line; print ""; done = 1 }
    { print }
    END { if (!done) print line }
  ' "$CONFIG" > "$tmp"
  chown --reference="$CONFIG" "$tmp"
  chmod --reference="$CONFIG" "$tmp"
  mv "$tmp" "$CONFIG"
}

# psql as the postgres superuser over the local socket.
psql_super() {
  (cd / && runuser -u postgres -- psql -X -q -At -v ON_ERROR_STOP=1 -d postgres "$@")
}

postgres_up() {
  id postgres >/dev/null 2>&1 && command -v psql >/dev/null 2>&1 &&
    psql_super -c 'select 1' >/dev/null 2>&1
}

# The major version the package manager would install, or nothing.
candidate_pg_major() {
  if [ "$1" = deb ]; then
    apt-cache show --no-all-versions postgresql 2>/dev/null |
      sed -nE 's/^Depends:.*postgresql-([0-9]+).*/\1/p' | head -n 1
  else
    rpm -q --qf '%{VERSION}\n' postgresql-server 2>/dev/null | grep -Eo '^[0-9]+' | head -n 1
  fi
}

# Installs, initializes and starts the distribution's PostgreSQL server unless
# one is already running here.
ensure_postgres() {
  local family="$1"
  if postgres_up; then
    say "using the PostgreSQL server already running on this machine"
    return
  fi
  if [ "$family" = deb ]; then
    apt-get update -qq </dev/null
    local major
    major="$(candidate_pg_major deb)"
    [ -n "$major" ] || die "this system offers no postgresql package; install PostgreSQL $MIN_PG_MAJOR or newer, or use --external-database"
    [ "$major" -ge "$MIN_PG_MAJOR" ] || die "this distribution's PostgreSQL is $major, Papyrus needs $MIN_PG_MAJOR or newer.
  Install a newer PostgreSQL (for example from apt.postgresql.org) and run this again,
  or use an external database: --external-database"
    say "installing PostgreSQL $major"
    DEBIAN_FRONTEND=noninteractive apt-get install -y -q postgresql </dev/null
  else
    local pm=dnf
    command -v dnf >/dev/null 2>&1 || pm=yum
    if ! rpm -q postgresql-server >/dev/null 2>&1; then
      # RHEL 8 and 9 default to older streams; ask for 16 where streams exist.
      local streams
      streams="$("$pm" module list -q postgresql 2>/dev/null || true)"
      if grep -qE '^postgresql[[:space:]]+16' <<<"$streams"; then
        "$pm" module reset -y -q postgresql </dev/null >/dev/null 2>&1 || true
        "$pm" module enable -y -q postgresql:16 </dev/null
      fi
      say "installing PostgreSQL"
      "$pm" install -y -q postgresql-server </dev/null
    fi
    local major
    major="$(candidate_pg_major rpm)"
    [ -n "$major" ] && [ "$major" -ge "$MIN_PG_MAJOR" ] || die "the installed PostgreSQL is ${major:-unknown}, Papyrus needs $MIN_PG_MAJOR or newer; use --external-database"
    if [ ! -f /var/lib/pgsql/data/PG_VERSION ]; then
      postgresql-setup --initdb
    fi
  fi
  if ! postgres_up && systemd_running; then
    systemctl enable --now postgresql.service
  fi
  local i
  for i in $(seq 1 30); do
    postgres_up && break
    sleep 1
  done
  postgres_up || die "PostgreSQL is installed but not running; start it and run this again"
}

# Lets the papyrus role sign in over TCP on loopback with its password. Some
# distributions default to ident there.
allow_password_login() {
  local hba marker="# papyrus: added by install.sh"
  hba="$(psql_super -c 'show hba_file')"
  [ -f "$hba" ] || die "cannot find pg_hba.conf ($hba)"
  if ! grep -qF "$marker" "$hba"; then
    sed -i "1i $marker\\nhost    $DB_NAME    $DB_ROLE    127.0.0.1/32    scram-sha-256\\nhost    $DB_NAME    $DB_ROLE    ::1/128         scram-sha-256" "$hba"
    psql_super -c 'select pg_reload_conf()' >/dev/null
  fi
}

# Prepares the papyrus role and database on the local server and prints the
# URL to use. Refuses a database that already holds data: it would belong to
# another master key.
provision_local_database() {
  local family="$1" version major port password owner tables
  ensure_postgres "$family"
  major="$(psql_super -c 'show server_version_num')"
  [ "$((major / 10000))" -ge "$MIN_PG_MAJOR" ] ||
    die "the running PostgreSQL is $((major / 10000)), Papyrus needs $MIN_PG_MAJOR or newer; use --external-database"
  version="$(psql_super -c 'show server_version')"
  port="$(psql_super -c 'show port')"

  owner="$(psql_super -c "select pg_get_userbyid(datdba) from pg_database where datname = '$DB_NAME'")"
  if [ -n "$owner" ]; then
    [ "$owner" = "$DB_ROLE" ] || die "a database named $DB_NAME already exists, owned by $owner; drop it or use --external-database"
    tables="$(psql_super -d "$DB_NAME" -c "select count(*) from pg_tables where schemaname = 'public'")"
    [ "$tables" = 0 ] || die "database $DB_NAME already holds data, which this new installation's master key could not read.
  If it is yours, point Papyrus at it with its original configuration and master.key;
  otherwise drop it first. Nothing was installed."
  fi

  password="$(head -c 32 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 32)"
  [ "${#password}" -ge 24 ] || die "could not generate a password"
  # Over stdin, so the password never shows up in the process list.
  psql_super >/dev/null <<SQL
\\set pw '$password'
select 'create role $DB_ROLE login' where not exists (select from pg_roles where rolname = '$DB_ROLE')\\gexec
alter role $DB_ROLE with login password :'pw';
select 'create database $DB_NAME owner $DB_ROLE' where not exists (select from pg_database where datname = '$DB_NAME')\\gexec
SQL
  allow_password_login
  say "PostgreSQL $version: role $DB_ROLE and database $DB_NAME are ready on port $port"
  LOCAL_DATABASE_URL="postgres://$DB_ROLE:$password@127.0.0.1:$port/$DB_NAME"
}

systemd_running() {
  [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1
}

# Migrates the configured database and enables and starts the service.
start_papyrus() {
  say "migrating the database"
  (cd / && runuser -u papyrus -- papyrus --config "$CONFIG" migrate) ||
    die "migrating the database failed; check database_url in $CONFIG, then run: sudo -u papyrus papyrus migrate && sudo systemctl enable --now papyrus"
  if systemd_running; then
    systemctl enable --now papyrus.service
    SERVICE_STATE="$(systemctl is-active papyrus.service 2>/dev/null || true)"
    say "papyrus.service is $SERVICE_STATE"
  else
    say "systemd is not running here; start Papyrus with: systemctl enable --now papyrus"
  fi
}

# Succeeds if version $1 is lower than version $2 (MAJOR.MINOR.PATCH).
version_lt() {
  local -a a b
  local i
  IFS=. read -r -a a <<<"$1"
  IFS=. read -r -a b <<<"$2"
  for i in 0 1 2; do
    if ((a[i] < b[i])); then return 0; fi
    if ((a[i] > b[i])); then return 1; fi
  done
  return 1
}

installed_version() {
  case "$1" in
    deb)
      dpkg-query -W -f='${db:Status-Status} ${Version}\n' papyrus 2>/dev/null |
        awk '$1 == "installed" { print $2 }' || true
      ;;
    rpm)
      rpm -q --qf '%{VERSION}\n' papyrus 2>/dev/null | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' || true
      ;;
  esac
}

main() {
  local external=0
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --external-database) external=1 ;;
      -h | --help) usage; return 0 ;;
      *) usage >&2; die "unknown argument '$1'" ;;
    esac
    shift
  done

  [ "$(id -u)" -eq 0 ] || die "run as root, for example: curl -fsSL ... | sudo bash"
  [ "$(uname -m)" = "x86_64" ] || die "only x86_64 is supported (this machine is $(uname -m))"
  command -v systemctl >/dev/null 2>&1 || die "systemd is required"
  command -v curl >/dev/null 2>&1 || command -v wget >/dev/null 2>&1 ||
    die "curl or wget is required"
  command -v sha256sum >/dev/null 2>&1 || die "sha256sum is required"

  local skip_signature=0 gpgv=""
  if [ "${PAPYRUS_INSECURE_SKIP_SIGNATURE:-}" = 1 ]; then
    [ -n "${PAPYRUS_RELEASE_BASE:-}" ] ||
      die "PAPYRUS_INSECURE_SKIP_SIGNATURE=1 works only together with PAPYRUS_RELEASE_BASE; nothing was installed"
    skip_signature=1
  else
    gpgv="$(find_gpgv)"
    [ -n "$gpgv" ] || die "gpgv is required to check the release signature (package gpgv on Debian and Ubuntu, gnupg2 on RHEL); nothing was installed"
  fi

  local family base pinned="${PAPYRUS_VERSION:-}"
  family="$(package_family)"
  if [ -n "$pinned" ] && ! [[ "$pinned" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    die "PAPYRUS_VERSION must be MAJOR.MINOR.PATCH, not '$pinned'"
  fi
  if [ -n "${PAPYRUS_RELEASE_BASE:-}" ]; then
    base="${PAPYRUS_RELEASE_BASE%/}"
  elif [ -n "$pinned" ]; then
    base="https://github.com/$REPO/releases/download/v$pinned"
  else
    base="https://github.com/$REPO/releases/latest/download"
  fi

  local tmp
  tmp="$(mktemp -d)"
  # shellcheck disable=SC2064
  trap "rm -rf '$tmp'" EXIT

  say "fetching $base/SHA256SUMS"
  fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" || die "cannot download $base/SHA256SUMS; nothing was installed"
  if [ "$skip_signature" = 1 ]; then
    printf 'papyrus-install: WARNING: not checking the signature of %s/SHA256SUMS (PAPYRUS_INSECURE_SKIP_SIGNATURE=1)\n' "$base" >&2
  else
    fetch "$base/SHA256SUMS.asc" "$tmp/SHA256SUMS.asc" ||
      die "cannot download $base/SHA256SUMS.asc, the signature of SHA256SUMS; nothing was installed"
    verify_signature "$tmp" "$gpgv"
    say "signature verified"
  fi

  local pattern
  if [ "$family" = deb ]; then
    pattern='^[0-9a-f]{64}  papyrus_[0-9]+\.[0-9]+\.[0-9]+_amd64\.deb$'
  else
    pattern='^[0-9a-f]{64}  papyrus-[0-9]+\.[0-9]+\.[0-9]+-1\.x86_64\.rpm$'
  fi
  local line count
  count="$(grep -cE "$pattern" "$tmp/SHA256SUMS" || true)"
  [ "$count" = 1 ] || die "SHA256SUMS lists $count $family packages, expected exactly one"
  line="$(grep -E "$pattern" "$tmp/SHA256SUMS")"

  local sum="${line%% *}" file="${line##* }" version
  version="${file#papyrus[_-]}"
  version="${version%%[_-]*}"
  if [ -n "$pinned" ] && [ "$version" != "$pinned" ]; then
    die "the release at $base is $version, not the requested $pinned"
  fi

  local current
  current="$(installed_version "$family")"
  if [ "$current" = "$version" ]; then
    say "Papyrus $version is already installed and up to date"
    return 0
  fi
  local downgrade=0
  if [ -n "$current" ] && version_lt "$version" "$current"; then
    if [ "${PAPYRUS_ALLOW_DOWNGRADE:-}" != 1 ]; then
      die "installed version $current is newer than $version; set PAPYRUS_ALLOW_DOWNGRADE=1 to downgrade"
    fi
    downgrade=1
  fi

  # How a fresh install gets its database. Updates never touch it.
  local plan=none db_url=""
  if [ -z "$current" ]; then
    if database_configured; then
      plan=existing
    elif [ -n "${PAPYRUS_DATABASE_URL:-}" ]; then
      plan=given
      db_url="$PAPYRUS_DATABASE_URL"
    elif [ "$external" = 1 ]; then
      plan=manual
    else
      plan=local
    fi
  fi
  if [ "$plan" = local ] || [ "$plan" = given ]; then
    command -v runuser >/dev/null 2>&1 || die "runuser (util-linux) is required"
  fi

  say "downloading $file"
  fetch "$base/$file" "$tmp/$file" || die "cannot download $base/$file"
  if ! (cd "$tmp" && printf '%s  %s\n' "$sum" "$file" | sha256sum -c --status); then
    die "checksum mismatch for $file; nothing was installed"
  fi
  say "checksum verified"

  # Before the package: if this fails, nothing is installed and a re-run
  # starts over.
  if [ "$plan" = local ]; then
    provision_local_database "$family"
    db_url="$LOCAL_DATABASE_URL"
  fi

  if [ "$family" = deb ]; then
    local args=(-y -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold)
    [ "$downgrade" = 1 ] && args+=(--allow-downgrades)
    DEBIAN_FRONTEND=noninteractive apt-get install "${args[@]}" "$tmp/$file" </dev/null
  else
    local pm=dnf
    command -v dnf >/dev/null 2>&1 || pm=yum
    if [ "$downgrade" = 1 ]; then
      "$pm" downgrade -y "$tmp/$file" </dev/null
    else
      "$pm" install -y "$tmp/$file" </dev/null
    fi
  fi

  local now
  now="$(installed_version "$family")"
  [ "$now" = "$version" ] || die "the package manager did not install $version (installed: ${now:-none})"

  if [ -n "$current" ]; then
    local state
    state="$(systemctl is-active papyrus 2>/dev/null || true)"
    say "updated Papyrus from $current to $version (service: ${state:-unknown})"
    return 0
  fi

  if [ "$plan" = manual ]; then
    cat <<EOF

Papyrus $version is installed. Next steps:

  1. Set database_url in $CONFIG (PostgreSQL $MIN_PG_MAJOR or newer).
  2. Create the database schema:
       sudo -u papyrus papyrus migrate
  3. Create the first administrator:
       sudo -u papyrus papyrus admin create --email you@example.com \\
         --first-name Ada --last-name Lovelace
  4. Start the service:
       sudo systemctl enable --now papyrus

Back up /etc/papyrus/master.key: without it, stored secrets cannot be decrypted.
EOF
    return 0
  fi

  if [ -n "$db_url" ]; then
    write_database_url "$db_url"
  fi
  SERVICE_STATE=""
  start_papyrus
  local headline="Papyrus $version is installed."
  [ "$SERVICE_STATE" = active ] && headline="Papyrus $version is installed and running on 127.0.0.1:8080."
  cat <<EOF

$headline

  Create the first administrator:
    sudo -u papyrus papyrus admin create --email you@example.com \\
      --first-name Ada --last-name Lovelace

  Then set public_url in $CONFIG to the address users will open, put a
  TLS-terminating reverse proxy in front of 127.0.0.1:8080, and run
  sudo systemctl restart papyrus.

Back up /etc/papyrus/master.key: without it, stored secrets cannot be decrypted.
EOF
}

main "$@"
