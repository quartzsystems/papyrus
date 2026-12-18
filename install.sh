#!/usr/bin/env bash
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# Installs Papyrus, or updates an existing installation in place. All data,
# configuration and the master key are kept.
#
#   curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo bash
#
# Environment:
#   PAPYRUS_VERSION=X.Y.Z       install this release instead of the latest
#   PAPYRUS_ALLOW_DOWNGRADE=1   allow installing an older version
#   PAPYRUS_RELEASE_BASE=URL    download from URL instead of GitHub (tests)
#
# This script only downloads, verifies and hands the package to apt or dnf.
# Everything that happens on install or upgrade lives in the package itself.

set -euo pipefail

REPO="quartzsystems/papyrus"

say() { printf 'papyrus-install: %s\n' "$*"; }
die() {
  printf 'papyrus-install: error: %s\n' "$*" >&2
  exit 1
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
  [ "$(id -u)" -eq 0 ] || die "run as root, for example: curl -fsSL ... | sudo bash"
  [ "$(uname -m)" = "x86_64" ] || die "only x86_64 is supported (this machine is $(uname -m))"
  command -v systemctl >/dev/null 2>&1 || die "systemd is required"
  command -v curl >/dev/null 2>&1 || command -v wget >/dev/null 2>&1 ||
    die "curl or wget is required"
  command -v sha256sum >/dev/null 2>&1 || die "sha256sum is required"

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
  fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" || die "cannot download $base/SHA256SUMS"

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

  say "downloading $file"
  fetch "$base/$file" "$tmp/$file" || die "cannot download $base/$file"
  if ! (cd "$tmp" && printf '%s  %s\n' "$sum" "$file" | sha256sum -c --status); then
    die "checksum mismatch for $file; nothing was installed"
  fi
  say "checksum verified"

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

  if [ -z "$current" ]; then
    cat <<EOF

Papyrus $version is installed. Next steps:

  1. Set database_url in /etc/papyrus/config.toml (PostgreSQL 15 or newer).
  2. Create the first administrator:
       sudo -u papyrus papyrus admin create --email you@example.com \\
         --first-name Ada --last-name Lovelace
     (run 'sudo -u papyrus papyrus migrate' first if the database is empty)
  3. Start the service:
       sudo systemctl enable --now papyrus

Back up /etc/papyrus/master.key: without it, stored secrets cannot be decrypted.
EOF
  else
    local state
    state="$(systemctl is-active papyrus 2>/dev/null || true)"
    say "updated Papyrus from $current to $version (service: ${state:-unknown})"
  fi
}

main "$@"
