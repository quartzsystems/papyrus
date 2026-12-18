# Papyrus

Self-hosted IT documentation platform: one instance, many client organizations.
Single static binary (Rust, axum, PostgreSQL) with the web UI (React, Vite) embedded,
shipped as `.deb` and `.rpm`. `docs/M0.md` is the founding handoff; `docs/ARCHITECTURE.md`
describes how the pieces fit.

Do not use the names "IT Glue" or "Kaseya", their logos or UI assets anywhere.

## Rules

- **Git.** One short line per commit message: no body, no trailers, no
  `Co-Authored-By`, no "Generated with", no emoji. Commit only as the configured git
  identity; never pass `--author`, set `GIT_AUTHOR_*`/`GIT_COMMITTER_*` or touch
  `git config user.*`. Push to `origin`; never force-push or rewrite history.
  Commit only when `just check` passes.
- **License header** on every source file (`.rs .ts .tsx .js .css .sql .sh .toml .yml`,
  `justfile`, systemd units, package scripts), after any shebang, followed by a blank
  line. Exempt: JSON, lockfiles, `.sqlx/`, `.html`, Markdown, `LICENSE`.
  `just check-headers` enforces it.
- **Dependencies** are added with `cargo add` / `bun add`, never by typing a version.
  Lockfiles are checked in.
- No `unwrap()`/`expect()` outside tests and startup. Clippy runs with `-D warnings`.
- No ORM. SQL lives in `src/database/migrations/*.sql` and `sqlx::query!` macros.
  After changing a query run `just prepare` and commit `.sqlx/`.
- **Version** lives only in `VERSION`. Crates stay at `0.1.0`, `package.json` at
  `0.0.0`; never bump them. Releases: see `docs/releasing.md`.
- Every handler calls `authz::authorize`; never inline permission checks.
  Every mutation writes an `audit_log` row in the same transaction.
- `src/web/app/src/api/schema.d.ts` is generated (`just gen-api`); never edit it.
- The web app is a blank scaffold until the UI milestone: no CSS, fonts, router,
  component, state or form libraries.

## Layout

```
src/core/model       domain types, ids, validation (no I/O)
src/core/release     VERSION and build id, read at build time
src/security/authn   argon2id, session and CSRF tokens
src/security/authz   authorize(actor, action, resource)
src/security/vault   envelope encryption (master key, seal/open)
src/database/db      pool, repositories, migration runner
src/database/migrations  NNNN_name.sql, forward-only
src/server/api       axum routes, middleware, OpenAPI; e2e tests in tests/
src/server/papyrus   the binary: config, CLI, tracing, embedded UI
src/web/app          Vite + React + TypeScript
src/packaging        systemd unit, sysusers, example config, package scripts
ci/                  version.sh, headers.sh, package.sh, install-test.sh
```

Dependency direction: `papyrus -> api -> db -> {model, authn, authz, vault}`; anything
may use `release`. Nothing in `core/` or `security/` depends on `db`, `api` or axum.

## Commands

Needs: Rust (pinned by `rust-toolchain.toml`), `just`, `bun`, Docker,
`shellcheck`, `cargo-deny`, `sqlx-cli` (`cargo install sqlx-cli --no-default-features
--features postgres,rustls`). On Windows, recipes run under Git for Windows' bash
(`C:/Program Files/Git/bin/bash.exe`); packaging and the static build need Linux
(CI, or Docker).

```
just db-up          start dev PostgreSQL (compose.dev.yml)
just dev            PostgreSQL + server (:8080) + Vite (:5173)
just check          everything CI checks; run before every commit
just fmt            format Rust
just test           Rust tests (needs just db-up)
just prepare        refresh the .sqlx/ offline query cache
just gen-api        regenerate src/web/app/src/api/schema.d.ts
just build          web build + static musl binary (Linux)
just package        .deb, .rpm and SHA256SUMS into dist/ (Linux)
just package-next   the same build as the next patch version, into dist-next/
just install-test IMAGE   install/update test in a container
```

`DATABASE_URL` defaults to the dev database,
`postgres://papyrus:papyrus@localhost:15432/papyrus`. The dev port is 15432
(`PAPYRUS_DEV_DB_PORT`) so it does not clash with a local PostgreSQL on 5432.
Query macros compile offline from `.sqlx/` (`SQLX_OFFLINE=true` in
`.cargo/config.toml`); `just check-sqlx` fails if that cache is stale.
