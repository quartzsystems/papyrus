#!/usr/bin/env bash
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# The root VERSION file is the only place the product version is written.
#
#   ci/version.sh                 print the version
#   ci/version.sh check [TAG]     validate VERSION; with TAG, also require
#                                 TAG == v<VERSION> and a CHANGELOG section
#   ci/version.sh notes           print the CHANGELOG section for VERSION
#   ci/version.sh prepare X.Y.Z   write VERSION and turn "Unreleased" into X.Y.Z

set -euo pipefail

cd "$(dirname "$0")/.."

VERSION_FILE=VERSION
CHANGELOG=CHANGELOG.md
SEMVER='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'

die() {
  echo "version.sh: $*" >&2
  exit 1
}

read_version() {
  [ -f "$VERSION_FILE" ] || die "$VERSION_FILE not found"
  local v
  v="$(tr -d '\r' < "$VERSION_FILE")"
  [ "$(printf '%s\n' "$v" | wc -l)" -eq 1 ] || die "$VERSION_FILE must hold one line"
  [[ "$v" =~ $SEMVER ]] || die "$VERSION_FILE must be MAJOR.MINOR.PATCH, found '$v'"
  printf '%s' "$v"
}

# Prints the body of the "## <version>" section, without the heading and
# without leading or trailing blank lines.
section() {
  local v="$1"
  awk -v v="$v" '
    /^## / {
      if (found) exit
      split($0, f, " ")
      if (f[2] == v) { found = 1; next }
    }
    found { print }
  ' "$CHANGELOG" | sed -e '/./,$!d' | sed -e ':a' -e '/^\n*$/{$d;N;ba' -e '}'
}

cmd_check() {
  local v tag="${1:-}"
  v="$(read_version)"
  if [ -n "$tag" ]; then
    [ "$tag" = "v$v" ] || die "tag '$tag' does not match VERSION (expected v$v)"
    [ -n "$(section "$v")" ] || die "$CHANGELOG has no non-empty section for $v"
  fi
  echo "version $v ok"
}

cmd_notes() {
  local v body
  v="$(read_version)"
  body="$(section "$v")"
  [ -n "$body" ] || die "$CHANGELOG has no non-empty section for $v"
  printf '%s\n' "$body"
}

cmd_prepare() {
  local new="${1:-}" today tmp
  [[ "$new" =~ $SEMVER ]] || die "usage: ci/version.sh prepare MAJOR.MINOR.PATCH"
  grep -q '^## Unreleased[[:space:]]*$' "$CHANGELOG" || die "$CHANGELOG has no '## Unreleased' section"
  [ -n "$(section Unreleased)" ] || die "the Unreleased section of $CHANGELOG is empty"
  [ -z "$(section "$new")" ] || die "$CHANGELOG already has a section for $new"
  today="$(date -u +%Y-%m-%d)"
  tmp="$(mktemp)"
  awk -v v="$new" -v d="$today" '
    /^## Unreleased[[:space:]]*$/ && !done { print; print ""; print "## " v " - " d; done = 1; next }
    { print }
  ' "$CHANGELOG" > "$tmp"
  mv "$tmp" "$CHANGELOG"
  printf '%s\n' "$new" > "$VERSION_FILE"
  echo "VERSION is now $new; review $CHANGELOG, then commit and push"
}

main() {
  case "${1:-}" in
    "") read_version; echo ;;
    check) shift; cmd_check "$@" ;;
    notes) cmd_notes ;;
    prepare) shift; cmd_prepare "$@" ;;
    *) die "unknown command '$1' (expected: check, notes, prepare)" ;;
  esac
}

main "$@"
