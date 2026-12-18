# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

set shell := ["bash", "-euo", "pipefail", "-c"]
set windows-shell := ["C:/Program Files/Git/bin/bash.exe", "-euo", "pipefail", "-c"]

export DATABASE_URL := env("DATABASE_URL", "postgres://papyrus:papyrus@127.0.0.1:" + env("PAPYRUS_DEV_DB_PORT", "15432") + "/papyrus")
export PAPYRUS_DATABASE_URL := env("PAPYRUS_DATABASE_URL", DATABASE_URL)

# List recipes.
default:
    @just --list

# Everything CI checks. Must pass before every commit.
check: fmt-check clippy deny check-sqlx test web-check check-headers check-version shellcheck check-api

# Format all Rust code.
fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

deny:
    cargo deny check

# Run all Rust tests (integration tests need DATABASE_URL; see `just db-up`):
# cargo-nextest runs every test binary at once, then cargo the doc tests,
# which nextest does not run.
test:
    cargo nextest run --workspace --no-tests=pass
    cargo test --workspace --doc

check-headers:
    ci/headers.sh

check-version:
    ci/version.sh check

shellcheck:
    shellcheck install.sh uninstall.sh ci/*.sh
    shellcheck -s sh src/packaging/scripts/package-hooks.sh src/packaging/scripts/deb/* src/packaging/scripts/rpm/*.sh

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

# Fail if the .sqlx/ cache does not match the queries (migrates DATABASE_URL first).
check-sqlx:
    sqlx migrate run --source src/database/migrations
    cargo sqlx prepare --workspace --check -- --all-targets

# Install the web app's dependencies from bun.lock.
web-install:
    cd src/web/app && bun install --frozen-lockfile

# Test, type-check and lint the web app. The tests run first: Vite's router
# plugin regenerates src/routeTree.gen.ts on the way.
web-check: web-install
    cd src/web/app && bun run test
    cd src/web/app && bun run typecheck
    cd src/web/app && bun run lint

# Run the web app's tests in watch mode.
web-test:
    cd src/web/app && bun x vitest

# Build the web app into src/web/app/dist.
web-build: web-install
    cd src/web/app && bun run build

# Static release binary with the web UI embedded (Linux, needs musl-tools).
build: web-build
    cargo build --release --locked --target x86_64-unknown-linux-musl -p papyrus
    @echo "built target/x86_64-unknown-linux-musl/release/papyrus"

# .deb, .rpm and SHA256SUMS into dist/ (Linux; see ci/package.sh).
package:
    ci/package.sh

# The same build packaged as the next patch version into dist-next/, for the
# update test (Linux).
package-next:
    ci/package.sh --out dist-next --version "$(ci/version.sh | awk -F. '{ print $1 "." $2 "." $3 + 1 }')"

# Install, re-run and update test in a container, e.g. `just install-test debian:12`.
# Needs dist/ and dist-next/ (just package package-next).
install-test image:
    ci/install-test.sh {{image}} dist dist-next

# Development: PostgreSQL, the server on :8080 and Vite on :5173 (hot reload).
# Open http://localhost:5173; /api is proxied to the server.
dev: db-up web-install
    mkdir -p .dev
    test -f .dev/master.key || (head -c 32 /dev/urandom | base64 > .dev/master.key && chmod 600 .dev/master.key)
    cargo run -q -p papyrus -- migrate
    trap 'kill 0' EXIT INT TERM; PAPYRUS_MASTER_KEY_FILE=.dev/master.key PAPYRUS_DATA_DIR=.dev cargo run -p papyrus -- serve & (cd src/web/app && bun run dev) & wait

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
