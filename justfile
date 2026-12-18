# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

set shell := ["bash", "-euo", "pipefail", "-c"]
set windows-shell := ["C:/Program Files/Git/bin/bash.exe", "-euo", "pipefail", "-c"]

export DATABASE_URL := env("DATABASE_URL", "postgres://papyrus:papyrus@localhost:5432/papyrus")

# List recipes.
default:
    @just --list

# Everything CI checks. Must pass before every commit.
check: fmt-check clippy deny test check-headers check-version shellcheck

# Format all Rust code.
fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

deny:
    cargo deny check

# Run all Rust tests (integration tests need DATABASE_URL; see `just db-up`).
test:
    cargo test --workspace

check-headers:
    ci/headers.sh

check-version:
    ci/version.sh check

shellcheck:
    shellcheck ci/*.sh
