#!/usr/bin/env bash
# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# Fails if any tracked (or new, non-ignored) source file lacks the license
# header. Usage: ci/headers.sh [FILE...]  (default: every file in the repository)

set -euo pipefail

cd "$(dirname "$0")/.."

L1="Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is"
L2="licensed under the terms of the MIT license which can be found in the"
L3="root directory of this project."

# Prints the comment style for a path, or nothing if the file is exempt.
style_for() {
  case "$1" in
    .sqlx/* | *.json | *.lock | *.html | *.md | LICENSE) ;;
    *.rs | *.ts | *.tsx | *.js | *.mjs | *.cjs) echo slash ;;
    *.css) echo block ;;
    *.sql) echo dash ;;
    *.sh | justfile | *.toml | *.yml | *.yaml | *.service | *.conf) echo hash ;;
    src/packaging/scripts/*) echo hash ;;
  esac
}

expected() {
  case "$1" in
    slash) printf '// %s\n// %s\n// %s\n\n' "$L1" "$L2" "$L3" ;;
    dash) printf -- '-- %s\n-- %s\n-- %s\n\n' "$L1" "$L2" "$L3" ;;
    hash) printf '# %s\n# %s\n# %s\n\n' "$L1" "$L2" "$L3" ;;
    block) printf '/*\n * %s\n * %s\n * %s\n */\n\n' "$L1" "$L2" "$L3" ;;
  esac
}

check_file() {
  local file="$1" style want lines start got first
  style="$(style_for "$file")"
  [ -n "$style" ] || return 0
  [ -f "$file" ] || return 0
  want="$(expected "$style")"
  # Number of header lines (command substitution dropped the final newlines).
  lines=$(($(printf '%s' "$want" | wc -l) + 1))
  first="$(head -n 1 "$file")"
  start=1
  [[ "$first" == '#!'* ]] && start=2
  got="$(sed -n "${start},$((start + lines - 1))p" "$file")"
  if [ "$got" != "$(printf '%s' "$want")" ]; then
    echo "missing or malformed license header: $file" >&2
    return 1
  fi
  if [ -n "$(sed -n "$((start + lines))p" "$file")" ]; then
    echo "license header must be followed by a blank line: $file" >&2
    return 1
  fi
}

main() {
  local failed=0 file
  if [ "$#" -gt 0 ]; then
    for file in "$@"; do check_file "$file" || failed=1; done
  else
    while IFS= read -r file; do
      check_file "$file" || failed=1
    done < <(git ls-files --cached --others --exclude-standard)
  fi
  if [ "$failed" -ne 0 ]; then
    echo "license header check failed" >&2
    exit 1
  fi
  echo "license headers ok"
}

main "$@"
