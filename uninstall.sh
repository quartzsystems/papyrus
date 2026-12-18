#!/usr/bin/env bash
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# Uninstalls Papyrus.
#
#   curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash
#   curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash -s -- --delete-data
#
# Without flags it removes the software and keeps everything else: the
# configuration, the master key, /var/lib/papyrus, the papyrus user and the
# database. Reinstalling brings it all back.
#
# --delete-data also drops the database and deletes /etc/papyrus (including
# master.key), /var/lib/papyrus and the papyrus user. It never drops the
# PostgreSQL role, never uninstalls PostgreSQL and never touches any database
# other than the one in database_url.

set -euo pipefail

CONF_DIR=/etc/papyrus
CONFIG=$CONF_DIR/config.toml
MASTER_KEY=$CONF_DIR/master.key
STATE_DIR=/var/lib/papyrus
BIN=/usr/bin/papyrus
SERVICE=papyrus.service
USER_NAME=papyrus
PACKAGE=papyrus

# Exit codes of `papyrus db drop` and `papyrus db wipe` (src/server/papyrus/src/db_cmd.rs).
DB_PERMISSION_DENIED=3
DB_UNREACHABLE=4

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

say() { printf 'papyrus-uninstall: %s\n' "$*"; }
warn() { printf 'papyrus-uninstall: warning: %s\n' "$*" >&2; }
die() {
  printf 'papyrus-uninstall: error: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
Usage: uninstall.sh [--delete-data [--yes] [--skip-database]] [--help]

Without flags: remove the Papyrus package and keep the configuration, the
master key, /var/lib/papyrus, the papyrus user and the database.

  --delete-data    Also drop the database and delete /etc/papyrus (including
                   master.key), /var/lib/papyrus and the papyrus user and
                   group. Asks you to type "delete" first. Cannot be undone.
  --yes            Do not ask (needed when there is no terminal to ask on).
  --skip-database  With --delete-data: leave the database alone and delete
                   only the local files, for when it cannot be reached.
  --help           Show this help.
EOF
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

package_installed() {
  case "$1" in
    deb) [ "$(dpkg-query -W -f='${db:Status-Status}' "$PACKAGE" 2>/dev/null || true)" = installed ] ;;
    rpm) rpm -q "$PACKAGE" >/dev/null 2>&1 ;;
  esac
}

systemd_running() {
  [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1
}

stop_service() {
  if systemd_running; then
    systemctl stop "$SERVICE" 2>/dev/null || true
  fi
  if command -v systemctl >/dev/null 2>&1; then
    systemctl disable "$SERVICE" >/dev/null 2>&1 || true
  fi
}

daemon_reload() {
  if systemd_running; then
    systemctl daemon-reload || true
  fi
}

# Removes the package. $2 is "keep" (leave configuration) or "purge".
remove_package() {
  local family="$1" mode="$2"
  if [ "$family" = deb ]; then
    local action=remove
    [ "$mode" = purge ] && action=purge
    DEBIAN_FRONTEND=noninteractive apt-get "$action" -y -q "$PACKAGE" </dev/null
  else
    local pm=dnf
    command -v dnf >/dev/null 2>&1 || pm=yum
    "$pm" remove -y -q "$PACKAGE" </dev/null
  fi
}

# Database facts from `papyrus db info` (never the password), or why not.
DB_NAME="" DB_HOST="" DB_PORT="" DB_LOCAL="" DB_ERROR=""

# Reads the database facts; on failure returns 1 with the reason in DB_ERROR.
read_database_info() {
  local info line
  if ! info="$("$BIN" --config "$CONFIG" db info 2>&1 </dev/null)"; then
    DB_ERROR="${info##*papyrus db: }"
    return 1
  fi
  while IFS= read -r line; do
    case "$line" in
      database=*) DB_NAME="${line#database=}" ;;
      host=*) DB_HOST="${line#host=}" ;;
      port=*) DB_PORT="${line#port=}" ;;
      local=*) DB_LOCAL="${line#local=}" ;;
    esac
  done <<<"$info"
  # The binary validates the name too; check again before it reaches psql.
  if ! [[ "$DB_NAME" =~ ^[A-Za-z_][A-Za-z0-9_]{0,62}$ ]]; then
    DB_ERROR="database name '$DB_NAME' is not a plain identifier"
    return 1
  fi
  case "${DB_NAME,,}" in
    postgres | template0 | template1)
      DB_ERROR="refusing to touch the $DB_NAME database"
      return 1
      ;;
  esac
  if ! [[ "$DB_PORT" =~ ^[0-9]+$ ]]; then
    DB_ERROR="unexpected database port '$DB_PORT'"
    return 1
  fi
}

database_label() {
  printf '"%s" on %s:%s' "$DB_NAME" "$DB_HOST" "$DB_PORT"
}

# Asks the user to type "delete". Reads from /dev/tty, since stdin is the
# script itself when piped from curl.
confirm_deletion() {
  local answer=""
  if ! { exec 3<>/dev/tty; } 2>/dev/null; then
    die "no terminal to confirm on; nothing was removed. Re-run with --delete-data --yes to delete without asking"
  fi
  printf 'Type "delete" to delete all of this permanently, anything else to cancel: ' >&3
  IFS= read -r answer <&3 || answer=""
  exec 3>&-
  if [ "$answer" != delete ]; then
    say "cancelled; nothing was removed"
    exit 1
  fi
}

# Drops the database as the postgres OS user, through the local socket.
drop_as_local_superuser() {
  [ "$DB_LOCAL" = yes ] || return 1
  id postgres >/dev/null 2>&1 || return 1
  command -v runuser >/dev/null 2>&1 || return 1
  command -v psql >/dev/null 2>&1 || return 1
  local args=(-X -q -v ON_ERROR_STOP=1 -v "dbname=$DB_NAME" -d postgres -p "$DB_PORT")
  [[ "$DB_HOST" == /* ]] && args+=(-h "$DB_HOST")
  # :"dbname" makes psql quote the name as an identifier.
  (cd / && printf 'DROP DATABASE IF EXISTS :"dbname" WITH (FORCE);\n' |
    runuser -u postgres -- psql "${args[@]}")
}

# Sets DB_RESULT to how the database went, or stops the script with
# everything still in place.
DB_RESULT=""
drop_database() {
  local rc=0
  say "dropping database $(database_label)"
  "$BIN" --config "$CONFIG" db drop --yes </dev/null || rc=$?
  if [ "$rc" -eq 0 ]; then
    DB_RESULT=dropped
    return
  fi
  if [ "$rc" -eq "$DB_UNREACHABLE" ]; then
    die "cannot reach database $(database_label). Nothing was removed: the package, configuration and master key are intact.
  Start PostgreSQL or fix database_url in $CONFIG, then run this again.
  To delete the local files anyway and leave the database as it is, add --skip-database."
  fi
  if [ "$rc" -ne "$DB_PERMISSION_DENIED" ]; then
    die "dropping database $(database_label) failed (exit $rc). Nothing else was removed; fix the problem and run this again."
  fi

  say "the configured role may not drop the database; trying the local PostgreSQL superuser"
  if drop_as_local_superuser; then
    DB_RESULT=dropped-by-superuser
    return
  fi

  say "no local superuser could drop it; emptying the database instead"
  rc=0
  "$BIN" --config "$CONFIG" db wipe --yes </dev/null || rc=$?
  if [ "$rc" -eq 0 ]; then
    DB_RESULT=wiped
    return
  fi
  die "could neither drop nor empty database $(database_label) (exit $rc). Nothing else was removed.
  Drop it as a PostgreSQL superuser:  DROP DATABASE \"$DB_NAME\" WITH (FORCE);
  then run this again with --delete-data --skip-database."
}

remove_user() {
  if getent passwd "$USER_NAME" >/dev/null 2>&1; then
    userdel "$USER_NAME" 2>/dev/null || warn "could not remove user $USER_NAME"
  fi
  if getent group "$USER_NAME" >/dev/null 2>&1; then
    groupdel "$USER_NAME" 2>/dev/null || warn "could not remove group $USER_NAME"
  fi
}

leftovers() {
  [ -e "$CONF_DIR" ] || [ -e "$STATE_DIR" ] || getent passwd "$USER_NAME" >/dev/null 2>&1
}

# Default mode: remove the software, keep everything else.
uninstall_keep_data() {
  local family="$1"
  if ! package_installed "$family"; then
    say "Papyrus is not installed; nothing to do"
    if leftovers; then
      say "configuration or data from an earlier installation remains; run with --delete-data to delete it"
    fi
    return 0
  fi

  local db=""
  if read_database_info; then
    db="$(database_label)"
  fi

  stop_service
  # RPM renames an edited config file to .rpmsave on removal; keep it in place.
  local saved=""
  if [ -f "$CONFIG" ]; then
    saved="$(mktemp)"
    cp -p "$CONFIG" "$saved"
  fi
  remove_package "$family" keep
  if [ -n "$saved" ]; then
    if [ ! -e "$CONFIG" ]; then
      if [ -e "$CONFIG.rpmsave" ]; then
        mv "$CONFIG.rpmsave" "$CONFIG"
      else
        cp -p "$saved" "$CONFIG"
      fi
    fi
    rm -f "$saved"
  fi
  daemon_reload
  package_installed "$family" && die "the package manager did not remove $PACKAGE"

  echo
  echo "Papyrus is uninstalled. Kept, so that reinstalling brings everything back:"
  echo
  printf '  %-26s %s\n' \
    "$CONFIG" "configuration" \
    "$MASTER_KEY" "encryption key for stored secrets" \
    "$STATE_DIR" "state" \
    "user and group $USER_NAME" "the service account" \
    "the database" "${db:-named in database_url}"
  cat <<EOF

To delete them later, reinstall Papyrus (install.sh) and run the uninstaller
with --delete-data, which also drops the database. Or delete them by hand:

  sudo rm -rf $CONF_DIR $STATE_DIR && sudo userdel $USER_NAME
  and drop the database as a PostgreSQL superuser: DROP DATABASE "<name>" WITH (FORCE);
EOF
}

uninstall_delete_data() {
  local family="$1" yes="$2" skip_db="$3" installed=0
  package_installed "$family" && installed=1

  if [ "$installed" -eq 0 ] && ! leftovers; then
    say "Papyrus is not installed and left nothing behind; nothing to do"
    return 0
  fi
  if [ "$installed" -eq 0 ] && [ "$skip_db" -eq 0 ]; then
    die "Papyrus is not installed, so its database cannot be dropped from here; nothing was removed.
  Reinstall it (install.sh) and run this again, or add --skip-database to delete only the local files."
  fi

  if [ "$skip_db" -eq 0 ]; then
    if ! read_database_info; then
      die "cannot tell which database to drop: $DB_ERROR
  Nothing was removed. Fix database_url in $CONFIG, or add --skip-database if there is no database."
    fi
  elif [ "$installed" -eq 1 ]; then
    read_database_info || true
  fi

  echo
  echo "This permanently deletes:"
  [ "$installed" -eq 1 ] && echo "  the papyrus package and its service"
  if [ "$skip_db" -eq 0 ]; then
    echo "  database $(database_label), with all its data"
  fi
  [ -e "$CONF_DIR" ] && echo "  $CONF_DIR, including the configuration and master.key"
  [ -e "$STATE_DIR" ] && echo "  $STATE_DIR"
  getent passwd "$USER_NAME" >/dev/null 2>&1 && echo "  the system user and group '$USER_NAME'"
  if [ "$skip_db" -eq 1 ]; then
    echo "It does NOT touch the database${DB_NAME:+ $(database_label)}, which keeps its data."
  fi
  echo "The PostgreSQL role and server are left as they are."
  echo

  if [ "$yes" -eq 0 ]; then
    confirm_deletion
  fi

  stop_service
  if [ "$skip_db" -eq 0 ]; then
    drop_database
  fi
  if [ "$installed" -eq 1 ]; then
    remove_package "$family" purge
    daemon_reload
    package_installed "$family" && die "the package manager did not remove $PACKAGE"
  elif [ "$family" = deb ] && dpkg-query -W "$PACKAGE" >/dev/null 2>&1; then
    # Removed earlier without purging: let dpkg forget its configuration files.
    dpkg --purge "$PACKAGE" >/dev/null 2>&1 || true
  fi
  rm -rf "$CONF_DIR" "$STATE_DIR"
  remove_user

  echo
  say "removed:"
  [ "$installed" -eq 1 ] && echo "  the papyrus package and its service"
  echo "  $CONF_DIR (configuration and master.key) and $STATE_DIR"
  echo "  the system user and group '$USER_NAME'"
  case "$DB_RESULT" in
    dropped) echo "  database $(database_label)" ;;
    dropped-by-superuser) echo "  database $(database_label), dropped by the local postgres superuser" ;;
    wiped)
      echo
      echo "The data in database $(database_label) is gone, but the empty database"
      echo "\"$DB_NAME\" still exists: the configured role may not drop it. A PostgreSQL"
      echo "superuser can:  DROP DATABASE \"$DB_NAME\";"
      ;;
  esac
  if [ "$skip_db" -eq 1 ]; then
    echo
    echo "The database${DB_NAME:+ $(database_label)} was NOT touched and still holds all its data."
  fi
}

main() {
  local delete_data=0 yes=0 skip_db=0
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --delete-data) delete_data=1 ;;
      --yes) yes=1 ;;
      --skip-database) skip_db=1 ;;
      -h | --help) usage; return 0 ;;
      *) usage >&2; die "unknown argument '$1'" ;;
    esac
    shift
  done
  if [ "$skip_db" -eq 1 ] && [ "$delete_data" -eq 0 ]; then
    die "--skip-database only makes sense with --delete-data"
  fi

  [ "$(id -u)" -eq 0 ] || die "run as root, for example: curl -fsSL ... | sudo bash"
  local family
  family="$(package_family)"

  if [ "$delete_data" -eq 1 ]; then
    uninstall_delete_data "$family" "$yes" "$skip_db"
  else
    uninstall_keep_data "$family"
  fi
}

main "$@"
