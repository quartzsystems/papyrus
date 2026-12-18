# Architecture

Papyrus is one Rust binary, `papyrus`, that serves a JSON API and the web UI, backed
by PostgreSQL. It is installed from a `.deb` or `.rpm` and runs under systemd.

## Processes and runtime

```
browser ──HTTPS──> reverse proxy ──HTTP──> papyrus serve ──> PostgreSQL
                                             │
                                             ├─ /api/v1/*      JSON API (axum)
                                             ├─ /api/openapi.json
                                             └─ everything else: embedded SPA
```

- `papyrus serve` listens on plain HTTP (`listen`, default `127.0.0.1:8080`). TLS is
  terminated by a reverse proxy in front of it.
- `papyrus migrate` applies the embedded migrations. The systemd unit runs it as
  `ExecStartPre`; `serve` refuses to start if the schema does not match the
  binary.
- Logs go to stdout (journald), as text or JSON (`log.format`).

## Crates

Code is grouped by kind under `src/`; each group holds small crates.

| Crate | Role | May depend on |
|---|---|---|
| `core/release` | `VERSION` and build id, read from the root `VERSION` file at build time | nothing |
| `core/model` | Domain types, typed ids (UUIDv7), validation | `release` |
| `security/authn` | argon2id password hashing, session tokens, CSRF tokens | `model` |
| `security/authz` | `authorize(actor, action, resource)` | `model` |
| `security/vault` | Envelope encryption: master key, data keys, seal/open | nothing |
| `database/db` | Pool, repositories (plain SQL via `sqlx::query!`), migrations | `model` |
| `server/api` | axum router, handlers, session middleware, OpenAPI | `db`, `model`, `authn`, `authz`, `vault`, `release` |
| `server/papyrus` | CLI, config, tracing, embedded UI, startup | everything |

`core/` and `security/` crates do no network or database I/O and do not depend on
axum or sqlx, so they are unit-tested without a database.

## Requests

1. tower-http layers: tracing, compression.
2. `/api/v1` routes are split into public (`health`, `ready`, `auth/login`) and
   protected. The protected router is wrapped in the session middleware: it reads
   the session cookie, looks up the session by the SHA-256 of its token, rejects
   with 401 problem+json if absent or expired, and for mutating methods requires the
   `X-CSRF-Token` header to match the session's CSRF token.
3. The handler builds an `authz::Actor` from the session and calls
   `authz::authorize(actor, action, resource)` before doing anything else.
4. Mutations run in a transaction that also inserts the `audit_log` row.
5. Errors are RFC 9457 `application/problem+json` with a stable `code`.

Every route is registered through `utoipa-axum`, so the OpenAPI document
(`papyrus openapi`, `/api/openapi.json`) always lists every route. The web client's
types (`src/web/app/src/api/schema.d.ts`) are generated from it.

## Data

- Primary keys are UUIDv7 generated in the application.
- `created_at`/`updated_at` on every table, `archived_at` instead of deletes.
- Tenant-owned tables carry `organization_id uuid not null` with an index.
- `audit_log` is append-only (a trigger rejects `UPDATE` and `DELETE`).
- Session tokens are stored only as SHA-256 hashes; passwords as argon2id PHC strings.

M0 tables: `users`, `sessions`, `organizations`, `audit_log`.

## Secrets

`vault` implements envelope encryption: the master key (32 random bytes, base64, in
`master_key_file`) wraps per-organization data keys; values are sealed with
XChaCha20-Poly1305 under a data key, with the owning row id as associated data. M0
loads and validates the master key at startup; credentials arrive in M2.

## Build and delivery

1. `bun` builds `src/web/app` into `src/web/app/dist`.
2. `cargo build --release --target x86_64-unknown-linux-musl` embeds `dist` with
   `rust-embed` and links a fully static binary. Debug builds do not embed: they
   proxy UI requests to the Vite dev server.
3. `ci/package.sh` wraps the binary into a `.deb` (cargo-deb) and an `.rpm`
   (cargo-generate-rpm), versioned from `VERSION`, and writes `SHA256SUMS`.
4. `install.sh` fetches the newest package, verifies its checksum, and hands it to
   `apt-get`/`dnf`. Package scripts own all install and upgrade behaviour.
