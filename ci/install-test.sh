#!/usr/bin/env bash
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# Install and update test for install.sh and the packages, in a container.
#
#   ci/install-test.sh IMAGE [DIST] [DIST_NEXT]
#
# DIST (default dist/) holds the packages of the real version; DIST_NEXT
# (default dist-next/) the same commit packaged as a higher version
# (ci/package.sh --out dist-next --version X.Y.Z). Both are served from a
# local HTTP server through PAPYRUS_RELEASE_BASE. systemd does not run in the
# container, so starting the service is not checked here.

set -euo pipefail

say() { printf '\n=== %s\n' "$*"; }
fail() {
  printf 'install-test: FAIL: %s\n' "$*" >&2
  exit 1
}

# Fails unless the installed binary reports version $1.
expect_version() {
  local got
  got="$(papyrus --version)"
  [[ "$got" == "papyrus $1 "* ]] || fail "$2 (papyrus --version: $got)"
}

# The version in a package directory, read from its SHA256SUMS.
dist_version() {
  sed -nE 's/^[0-9a-f]{64}  papyrus_([0-9]+\.[0-9]+\.[0-9]+)_amd64\.deb$/\1/p' "$1/SHA256SUMS"
}

host() {
  local image="$1" dist="${2:-dist}" next="${3:-dist-next}"
  cd "$(dirname "$0")/.."
  for d in "$dist" "$next"; do
    [ -f "$d/SHA256SUMS" ] || fail "$d/SHA256SUMS missing; run ci/package.sh first"
  done
  local repo dist_abs next_abs
  repo="$(pwd)"
  dist_abs="$(cd "$dist" && pwd)"
  next_abs="$(cd "$next" && pwd)"
  # Git for Windows: hand Docker Windows paths and stop MSYS path rewriting.
  if pwd -W >/dev/null 2>&1; then
    repo="$(pwd -W)"
    dist_abs="$(cd "$dist" && pwd -W)"
    next_abs="$(cd "$next" && pwd -W)"
    export MSYS_NO_PATHCONV=1
  fi
  docker run --rm \
    -v "$repo:/repo:ro" -v "$dist_abs:/dist:ro" -v "$next_abs:/dist-next:ro" \
    "$image" bash /repo/ci/install-test.sh --inside
}

inside() {
  # shellcheck disable=SC1091
  . /etc/os-release
  say "preparing $PRETTY_NAME"
  if command -v apt-get >/dev/null; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq curl ca-certificates python3 systemd >/dev/null
  else
    dnf install -y -q python3 systemd >/dev/null
  fi

  local v1 v2 rel=/srv/release
  v1="$(dist_version /dist)"
  v2="$(dist_version /dist-next)"
  [ -n "$v1" ] && [ -n "$v2" ] || fail "cannot read versions from SHA256SUMS"
  [ "$v1" != "$v2" ] || fail "both package sets are version $v1"
  mkdir -p "$rel/v1" "$rel/v2" "$rel/bad"
  cp /dist/SHA256SUMS /dist/*.deb /dist/*.rpm "$rel/v1/"
  cp /dist-next/SHA256SUMS /dist-next/*.deb /dist-next/*.rpm "$rel/v2/"
  # A release whose checksums do not match its packages.
  cp /dist-next/*.deb /dist-next/*.rpm "$rel/bad/"
  sed -E 's/^[0-9a-f]{64}/0000000000000000000000000000000000000000000000000000000000000000/' \
    /dist-next/SHA256SUMS > "$rel/bad/SHA256SUMS"

  # No --directory: AlmaLinux 8 ships Python 3.6.
  (cd "$rel" && exec python3 -m http.server 8000 --bind 127.0.0.1 >/tmp/http.log 2>&1) &
  local up=0
  for _ in $(seq 1 50); do
    if curl -fsS -o /dev/null http://127.0.0.1:8000/v1/SHA256SUMS 2>/dev/null; then
      up=1
      break
    fi
    sleep 0.2
  done
  [ "$up" = 1 ] || fail "local HTTP server did not start: $(cat /tmp/http.log)"
  local base=http://127.0.0.1:8000

  say "fresh install of $v1"
  PAPYRUS_RELEASE_BASE="$base/v1" bash /repo/install.sh
  expect_version "$v1" "fresh install"
  id papyrus >/dev/null || fail "papyrus user missing"
  [ "$(stat -c '%a %U' /etc/papyrus/master.key)" = "600 papyrus" ] || fail "master.key permissions"
  [ "$(stat -c '%a %G' /etc/papyrus/config.toml)" = "640 papyrus" ] || fail "config.toml permissions"
  [ -d /var/lib/papyrus ] || fail "/var/lib/papyrus missing"

  say "re-run is a no-op"
  local key_before out
  key_before="$(sha256sum /etc/papyrus/master.key)"
  out="$(PAPYRUS_RELEASE_BASE="$base/v1" bash /repo/install.sh)"
  echo "$out"
  grep -q "up to date" <<<"$out" || fail "second run did not report up to date"
  [ "$(sha256sum /etc/papyrus/master.key)" = "$key_before" ] || fail "master.key changed on re-run"

  say "edit config, add state"
  sed -i 's|^public_url = .*|public_url = "https://docs.install-test.example"|' /etc/papyrus/config.toml
  echo '# edited by install-test' >> /etc/papyrus/config.toml
  echo "marker $$" > /var/lib/papyrus/install-test-marker
  local config_sum key_sum marker_sum
  config_sum="$(sha256sum /etc/papyrus/config.toml)"
  key_sum="$(sha256sum /etc/papyrus/master.key)"
  marker_sum="$(sha256sum /var/lib/papyrus/install-test-marker)"

  say "a corrupted release is refused"
  if PAPYRUS_RELEASE_BASE="$base/bad" bash /repo/install.sh; then
    fail "install.sh accepted a package with a wrong checksum"
  fi
  expect_version "$v1" "version changed after the refused install"

  say "update to $v2"
  out="$(PAPYRUS_RELEASE_BASE="$base/v2" bash /repo/install.sh)"
  echo "$out"
  grep -q "updated Papyrus from $v1 to $v2" <<<"$out" || fail "update not reported"
  expect_version "$v2" "update"
  [ "$(sha256sum /etc/papyrus/config.toml)" = "$config_sum" ] || fail "config.toml changed on update"
  [ "$(sha256sum /etc/papyrus/master.key)" = "$key_sum" ] || fail "master.key changed on update"
  [ "$(sha256sum /var/lib/papyrus/install-test-marker)" = "$marker_sum" ] || fail "state marker changed on update"
  grep -q '^# edited by install-test$' /etc/papyrus/config.toml || fail "config edit lost"

  say "no silent downgrade"
  if PAPYRUS_RELEASE_BASE="$base/v1" bash /repo/install.sh; then
    fail "install.sh downgraded without PAPYRUS_ALLOW_DOWNGRADE"
  fi
  expect_version "$v2" "version changed after the refused downgrade"

  say "PASS on $PRETTY_NAME: install $v1, no-op re-run, update to $v2 with config, key and state kept"
}

main() {
  if [ "${1:-}" = "--inside" ]; then
    inside
  elif [ "$#" -ge 1 ]; then
    host "$@"
  else
    echo "usage: ci/install-test.sh IMAGE [DIST] [DIST_NEXT]" >&2
    exit 2
  fi
}

main "$@"
