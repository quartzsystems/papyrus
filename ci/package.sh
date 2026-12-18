#!/usr/bin/env bash
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# Builds the release packages. The only thing that does; CI and `just package`
# both call it. Needs Linux x86_64 with musl-tools, bun, cargo-deb and
# cargo-generate-rpm.
#
#   ci/package.sh [--out DIR] [--skip-build] [--version X.Y.Z]
#
# Writes into DIR (default dist/):
#   papyrus_<version>_amd64.deb
#   papyrus-<version>-1.x86_64.rpm
#   install.sh
#   uninstall.sh
#   SHA256SUMS      checksums of all of the above
#
# It fails if the release signing key inline in install.sh or uninstall.sh
# differs from src/packaging/release-signing-key.asc. The release workflow
# signs SHA256SUMS (SHA256SUMS.asc) after this; see docs/releasing.md.
#
# The version comes from ci/version.sh. --version is for the install/update
# test only: it rebuilds this commit as if VERSION said X.Y.Z.

set -euo pipefail

cd "$(dirname "$0")/.."

TARGET=x86_64-unknown-linux-musl
RELEASE_KEY=src/packaging/release-signing-key.asc

die() {
  echo "package.sh: $*" >&2
  exit 1
}

# Fails unless the key block inline in script $1 is exactly $RELEASE_KEY.
check_inline_key() {
  local script="$1"
  sed -n '/^-----BEGIN PGP PUBLIC KEY BLOCK-----$/,/^-----END PGP PUBLIC KEY BLOCK-----$/p' "$script" |
    cmp -s - "$RELEASE_KEY" ||
    die "the release key inline in $script differs from $RELEASE_KEY"
}

main() {
  local out=dist skip_build=0 override="" version
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --out) out="$2"; shift 2 ;;
      --skip-build) skip_build=1; shift ;;
      --version) override="$2"; shift 2 ;;
      *) die "unknown argument '$1'" ;;
    esac
  done

  version="$(ci/version.sh)"
  if [ -n "$override" ]; then
    [[ "$override" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "--version must be MAJOR.MINOR.PATCH"
    version="$override"
  fi

  for tool in cargo bun cargo-deb cargo-generate-rpm sha256sum file; do
    command -v "$tool" >/dev/null || die "$tool is required"
  done
  [ -f "$RELEASE_KEY" ] || die "$RELEASE_KEY not found"
  check_inline_key install.sh
  check_inline_key uninstall.sh

  if [ "$skip_build" -eq 0 ]; then
    (cd src/web/app && bun install --frozen-lockfile && bun run build)
    PAPYRUS_VERSION_OVERRIDE="$override" \
      cargo build --release --locked --target "$TARGET" -p papyrus
  fi

  local bin="${CARGO_TARGET_DIR:-target}/$TARGET/release/papyrus"
  [ -x "$bin" ] || die "$bin not found; build first or drop --skip-build"
  local kind
  kind="$(file "$bin")"
  case "$kind" in
    *"statically linked"* | *"static-pie linked"*) ;;
    *) die "$bin is not statically linked: $kind" ;;
  esac
  local reported
  reported="$("$bin" --version)"
  [[ "$reported" == "papyrus $version "* ]] || die "binary reports '$reported', expected version $version"

  mkdir -p "$out"
  local deb="papyrus_${version}_amd64.deb"
  local rpm="papyrus-${version}-1.x86_64.rpm"
  rm -f "$out/$deb" "$out/$rpm" "$out/install.sh" "$out/uninstall.sh" "$out/SHA256SUMS"

  cargo deb -p papyrus --no-build --no-strip --target "$TARGET" \
    --deb-version "$version" --output "$out/$deb"
  cargo generate-rpm -p src/server/papyrus --target "$TARGET" \
    --set-metadata "version = \"$version\"" --output "$out/$rpm"

  local script
  for script in install.sh uninstall.sh; do
    [ -f "$script" ] || die "$script not found"
    cp "$script" "$out/$script"
  done
  (cd "$out" && sha256sum "$deb" "$rpm" install.sh uninstall.sh > SHA256SUMS)

  echo "packaged $version into $out/:"
  ls -l "$out"
  echo "release assets (SHA256SUMS):"
  cat "$out/SHA256SUMS"
}

main "$@"
