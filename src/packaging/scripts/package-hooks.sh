#!/bin/sh
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# Install, upgrade and removal logic shared by the .deb and .rpm maintainer
# scripts, installed as /usr/lib/papyrus/package-hooks.sh. Both package formats
# call the same functions, so apt, dnf and install.sh all behave the same.
#
# Nothing here drops, truncates or re-initializes data. The master key is
# created once and never replaced: losing it makes every stored secret
# unrecoverable.
#
#   package-hooks.sh install    after first installation
#   package-hooks.sh upgrade    after an upgrade
#   package-hooks.sh remove     before removal (not on upgrade)

set -eu

USER_NAME=papyrus
CONF_DIR=/etc/papyrus
CONFIG=$CONF_DIR/config.toml
EXAMPLE=/usr/share/papyrus/config.example.toml
MASTER_KEY=$CONF_DIR/master.key
STATE_DIR=/var/lib/papyrus

systemd_running() {
  [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1
}

create_user() {
  if ! getent group "$USER_NAME" >/dev/null 2>&1; then
    groupadd --system "$USER_NAME"
  fi
  if ! getent passwd "$USER_NAME" >/dev/null 2>&1; then
    useradd --system --gid "$USER_NAME" --home-dir "$STATE_DIR" --no-create-home \
      --shell /usr/sbin/nologin --comment "Papyrus documentation platform" "$USER_NAME"
  fi
}

# Directories, config and master key. Idempotent: existing files keep their
# contents; only missing pieces are created.
ensure_files() {
  create_user

  if [ ! -d "$CONF_DIR" ]; then
    install -d -m 0750 -o root -g "$USER_NAME" "$CONF_DIR"
  fi
  chgrp "$USER_NAME" "$CONF_DIR"
  chmod 0750 "$CONF_DIR"

  if [ ! -e "$CONFIG" ]; then
    install -m 0640 -o root -g "$USER_NAME" "$EXAMPLE" "$CONFIG"
  fi
  # The config may hold the database password: readable by papyrus, not others.
  chgrp "$USER_NAME" "$CONFIG"
  chmod 0640 "$CONFIG"

  if [ ! -e "$MASTER_KEY" ]; then
    tmp="$MASTER_KEY.new.$$"
    (
      umask 077
      head -c 32 /dev/urandom | base64 > "$tmp"
    )
    chown "$USER_NAME:$USER_NAME" "$tmp"
    chmod 0600 "$tmp"
    mv "$tmp" "$MASTER_KEY"
    echo "papyrus: generated $MASTER_KEY; back it up, it cannot be recreated"
  fi

  if [ ! -d "$STATE_DIR" ]; then
    install -d -m 0750 -o "$USER_NAME" -g "$USER_NAME" "$STATE_DIR"
  fi
}

case "${1:-}" in
  install)
    ensure_files
    if systemd_running; then
      systemctl daemon-reload || true
    fi
    # Deliberately not enabled or started: database_url must be set first.
    ;;
  upgrade)
    ensure_files
    if systemd_running; then
      systemctl daemon-reload || true
      # Restarts only if it was running; the unit migrates before serving.
      systemctl try-restart papyrus.service || true
    fi
    ;;
  remove)
    if systemd_running; then
      systemctl stop papyrus.service || true
    fi
    if command -v systemctl >/dev/null 2>&1; then
      systemctl disable papyrus.service >/dev/null 2>&1 || true
    fi
    ;;
  *)
    echo "usage: $0 install|upgrade|remove" >&2
    exit 2
    ;;
esac
