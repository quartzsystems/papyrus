# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

set shell := ["bash", "-euo", "pipefail", "-c"]
set windows-shell := ["C:/Program Files/Git/bin/bash.exe", "-euo", "pipefail", "-c"]

export DATABASE_URL := env("DATABASE_URL", "postgres://papyrus:papyrus@localhost:" + env("PAPYRUS_DEV_DB_PORT", "15432") + "/papyrus")
export PAPYRUS_DATABASE_URL := env("PAPYRUS_DATABASE_URL", DATABASE_URL)

# List recipes.
default:
    @just --list

# Everything CI checks. Must pass before every commit.
check: fmt-check clippy deny check-sqlx test check-headers check-version shellcheck check-api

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

# Start the development PostgreSQL.
db-up:
    docker compose -f compose.dev.yml up -d --wait

# Stop the development PostgreSQL (data is kept in a volume).
db-down:
    docker compose -f compose.dev.yml down

# Apply migrations to DATABASE_URL.
migrate:
    cargo run -q -p papyrus -- migrate

# Refresh the .sqlx/ offline query cache from the dev database.
prepare:
    sqlx migrate run --source src/database/migrations
    cargo sqlx prepare --workspace -- --all-targets

# Fail if the .sqlx/ cache does not match the queries.
check-sqlx:
    cargo sqlx prepare --workspace --check -- --all-targets

# Install the web app's dependencies from bun.lock.
web-install:
    cd src/web/app && bun install --frozen-lockfile

# Print the generated TypeScript API schema, with license header.
_api-schema:
    @printf '%s\n' "// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is" "// licensed under the terms of the MIT license which can be found in the" "// root directory of this project." ""
    @cargo run -q -p papyrus -- openapi | (cd src/web/app && bun x --bun openapi-typescript)

# Regenerate src/web/app/src/api/schema.d.ts from `papyrus openapi`.
gen-api:
    just _api-schema > src/web/app/src/api/schema.d.ts

# Fail if the checked-in schema.d.ts differs from `papyrus openapi`.
check-api:
    just _api-schema | diff -u src/web/app/src/api/schema.d.ts - && echo "schema.d.ts is current"
