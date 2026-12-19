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
| `security/authn` | argon2id password hashing, session tokens, CSRF tokens, TOTP, recovery codes | `model` |
| `security/authz` | `authorize(actor, action, resource)` | `model` |
| `security/vault` | Envelope encryption: master key, data keys, seal/open | nothing |
| `database/db` | Pool, repositories (plain SQL via `sqlx::query!`), migrations, instance keys | `model`, `vault` |
| `server/api` | axum router, handlers, session middleware, OpenAPI | `db`, `model`, `authn`, `authz`, `vault`, `release` |
| `server/papyrus` | CLI, config, tracing, embedded UI, startup | everything |

`core/` and `security/` crates do no network or database I/O and do not depend on
axum or sqlx, so they are unit-tested without a database.

## Requests

1. The client address is worked out once per request (`client_ip.rs`): the TCP
   peer, or, when the peer is in `trusted_proxies` (default loopback), the
   right-most `X-Forwarded-For` entry that is not itself a trusted proxy.
   `ClientIp` reads it, so the rate limits, sessions, sign-in challenges and
   audit rows all name the real client.
   tower-http layers: tracing, compression, and one (`serve.rs`) that gives every
   response, API and web UI alike, a Content Security Policy (`default-src 'self'`;
   inline styles only, for Mantine; no frames, no plugins), HSTS, `Referrer-Policy:
   no-referrer`, `nosniff`, `X-Frame-Options: DENY` and a `Permissions-Policy`,
   unless the handler set its own; `/api/` responses without a `Cache-Control` get
   `no-store`. Pictures and logos keep `immutable` and their `sandbox` policy; the
   debug-only Swagger page at `/api/docs` has its own policy for its CDN.
2. `/api/v1` routes are split into public (`health`, which answers only
   `{"status": "ok"}`, `ready`, `auth/login`,
   `auth/mfa/verify`) and protected. The protected router is wrapped in the session
   middleware: it reads the session cookie, looks up the session by the SHA-256 of
   its token, rejects with 401 problem+json if absent or expired, and for mutating
   methods requires the `X-CSRF-Token` header to match the session's CSRF token.
   While the instance requires MFA and the session's user has none, it lets through
   only `MFA_ENROLLMENT_ROUTES` (`session.rs`) and answers everything else with
   `403 mfa_enrollment_required`. The same query that loads the session reads that
   setting. Before that, a user who must replace a temporary password gets only
   `PASSWORD_CHANGE_ROUTES` and `403 password_change_required` for the rest.
3. The handler builds an `authz::Actor` from the session and calls
   `authz::authorize(actor, action, resource)` before doing anything else.
   An organization the actor cannot access does not exist for them: every route
   that names one goes through `organizations::authorize_in`, which answers
   `404 No such organization` for it (by id or short id alike) and keeps `403`
   for one they see but may not act on, as passwords they may not see are 404.
   `GET /users` and `GET /groups` leave out of `organization_ids` the
   organizations the actor cannot access, and an update keeps those it was not
   shown. Nobody gives a role with a permission they lack, or changes, deletes or
   resets the password or second factor of a user who has one: the user routes
   check `Action::RoleAssign` against the role's permission set
   (`Resource::Permissions`, a custom role's loaded by `users::authorize_role`),
   for the role given and for the target's current one. Administrators have
   every permission, so this never stops them.
4. Mutations run in a transaction that also inserts the `audit_log` row.
5. Errors are RFC 9457 `application/problem+json` with a stable `code`.

Every route is registered through `utoipa-axum`, so the OpenAPI document
(`papyrus openapi`, `/api/openapi.json`) always lists every route. The web client's
types (`src/web/app/src/api/schema.d.ts`) are generated from it.

## Data

- Primary keys are UUIDv7 generated in the application.
- `created_at`/`updated_at` on every table, `archived_at` instead of deletes.
  `documents` is the exception: its `updated_at` and `updated_by` stay null
  until someone changes the document, so the list can tell "never changed"
  from "changed"; moving or archiving one does not count.
- Tenant-owned tables carry `organization_id uuid not null` with an index.
- `audit_log` is append-only (a trigger rejects `UPDATE` and `DELETE`).
- Session tokens are stored only as SHA-256 hashes; passwords as argon2id PHC strings.
- The session cookie is `__Host-papyrus_session`: the prefix makes the browser
  refuse it unless it is `Secure`, `Path=/` and without `Domain`, so no other
  host under the same domain can set or shadow it. The MFA cookie's narrower
  `Path` allows only `__Secure-`. Sign-out also clears the pre-prefix
  `papyrus_session` name, which is never read.

M0 tables: `users`, `sessions`, `organizations`, `audit_log`.

## Signing in

1. `POST /auth/login` checks the password (argon2id, in `spawn_blocking`). A user
   without a second factor gets a session at once: `200`, `SessionInfo` and the
   `__Host-papyrus_session` cookie. A failure writes `auth.login_failed` with the
   address only when it parses as one, else `{ "email": null, "malformed": true }`,
   so a password typed into the wrong field is never stored. An `email` over 254
   bytes or a `password` over `authn::MAX_PASSWORD_BYTES` is refused at once,
   with no lookup and no hashing.
2. A user with a confirmed TOTP authenticator gets `202` and an `MfaChallenge`
   instead, and a `__Secure-papyrus_mfa` cookie (`SameSite=Strict`, sent only to
   `/api/v1/auth/mfa`, five minutes). Its token's SHA-256 is a `login_challenges`
   row, not a session: nothing behind the session middleware accepts it.
3. `POST /auth/mfa/verify` takes a six-digit code or a recovery code. A right one
   deletes the challenge and starts the session through the same function the
   password-only path uses. A TOTP step is accepted only if it is newer than the
   user's `last_used_step`, in one `UPDATE`, so a code cannot be replayed.
4. Wrong codes count against the challenge (five end it), against the user (ten in
   a row lock code entry for 15 minutes, in `user_totp`) and in the in-memory login
   rate limiter like wrong passwords.
5. The rate limiter (`rate_limit.rs`) counts every password or code attempt when
   it starts, under the same lock as the check, before any hashing, so attempts
   sent at once cannot all pass; a right one is given back. Per 15 minutes it
   allows 30 attempts per client address, 5 per address and account together, and
   50 per account from all addresses, so nobody locks a known user out from one
   address. Every argon2id run in `api` goes through `hashing.rs`: a semaphore
   with one slot per core, waited on for at most two seconds, then `503 busy` with
   `Retry-After: 1`.

The `security` row of `settings` holds `require_mfa` and the password policy. With
`require_mfa` on, a user without a second factor signs in with the password and
gets `mfa_enrollment_required: true`; the web app's sign-in card then walks them
through enrollment (`/me/mfa/totp/enroll`, `/me/mfa/totp/confirm`) before anything
else.

A password someone else set is temporary: the one a user is created with, and
one an administrator or user manager sets (`POST /users/{id}/password`, or
`papyrus admin reset-password`). `users.password_change_required` is set with it
and `password_expires_at` seven days on; after that the login answers
`invalid_credentials` as for a wrong password. Until the user chooses their own
(`POST /me/password`), `require_session` lets through only `GET /me`,
`POST /me/password`, `GET /password-policy` and `POST /auth/logout`, and every
other route is `403 password_change_required`. This gate runs before the MFA one,
so a new user on an instance that requires two-factor authentication first
chooses a password, then sets up the authenticator. Changing one's own password
needs the current one, and a code when two-factor authentication is on; it ends
every other session of the user. Setting one for someone else ends all of theirs.

A session lasts 12 hours from signing in (`expires_at`) and ends sooner when it is
unused for the instance's idle timeout (`idle_timeout_minutes` in the `security`
settings, 5 to 720, default 30). `sessions.last_seen_at` is checked in the same
query that loads the session, and `require_session` moves it forward at most once
a minute, so a busy session costs one write a minute. `GET /me/sessions` lists a
user's live sessions; `DELETE /me/sessions/{id}` ends another one of their own
(`auth.session_revoked`), and is 404 for anyone else's and 409 for the one making
the request.

## Secrets

`vault` implements envelope encryption: the master key (32 random bytes, base64, in
`master_key_file`) wraps data keys; values are sealed with XChaCha20-Poly1305 under a
data key, with the owning row id as associated data.

- `papyrus keys` (`keys_cmd.rs`, `db::rotation`) replaces the master key, an
  instance key or an organization's data key, rewriting what it protected in one
  transaction and reopening it all with the new key before committing.
- Each organization has its own data key, in `organization_keys`, created on first
  use. It is wrapped by the `organizations` instance key (not by the master key,
  which `serve` does not keep), with the organization id as associated data.
- Stored passwords (`passwords`) keep their value in `password_sealed`, their
  TOTP secret in `otp_sealed` and their notes in `notes_sealed`, each sealed with
  the organization's key. The associated data names the column and the row:
  `password:`, `otp:` or `notes:` followed by the 16 bytes of the password id
  (`db::passwords::password_aad`, `otp_aad`, `notes_aad`), so a value copied to
  another column or row does not open. `papyrus serve` converts what older
  builds stored (value and secret sealed with the bare id) before it listens, one
  transaction per organization, and refuses to start on a value that opens
  either way. Migration 0021 drops the old plaintext `notes` column, which
  `serve` emptied when it sealed the notes into `notes_sealed`; it refuses to run
  while any row still holds notes text there, so a database that skipped that
  step loses nothing (start the previous build once, then migrate).
  Names, usernames, URLs and categories stay in plaintext so lists can show,
  search and sort them; put nothing secret in them. `GET /passwords/{id}` opens
  the notes; lists never include them. Values and secrets are never read back:
  `POST /passwords/{id}/reveal` returns the value and `POST /passwords/{id}/otp`
  the current code, both `Cache-Control: no-store`, and each writes an audit row
  (`password.reveal`, `password.otp`). Together they are limited to 60 a minute per
  user (`rate_limit::RevealLimiter`, in memory); past that they are `429`, and the
  first refusal in each minute writes `password.reveal_throttled`. The web app
  hides a shown value or code after 30 seconds and when the tab is hidden, and
  30 seconds after copying one empties the clipboard if it still holds it
  (`passwords/reveal.ts`; when the browser does not let it read the clipboard,
  it leaves it alone). Changes log
  which fields changed, never
  values or notes. `strength` keeps the value's score (0 to 4) from when it was
  saved, from `model::Strength`; the web app's `passwordStrength.ts` is the same
  rule, for the meter while typing, and both are tested on the same examples.
- Who may do what follows the Documentation permissions: everyone in the
  organization reads and reveals, `documentation.create` adds passwords and
  folders, `documentation.edit` changes them, `documentation.delete` archives
  and restores. Passwords of an archived organization are read-only.
- On top of that, each password's `access` says who sees it: `organization`
  (everyone with access to it), `specific` (the users in
  `password_access_users` and members of the groups in
  `password_access_groups`) or `private` (only `created_by`). Administrators and
  the creator always see it. `db::passwords::{list, visible, count_visible}`
  apply the rule; a password someone may not see answers 404 to them.
- Every create, change and restore of a password records a row in
  `password_revisions` (`db::password_revisions::record`), the newest being the
  live version. A revision copies the sealed value, TOTP secret and notes byte
  for byte, still sealed for the password's id, so restoring one
  (`POST /passwords/{id}/revisions/{version_id}/restore`) puts them back
  unopened; reveal and otp take `?version_id=` to read a revision's. The web app
  addresses a version by its nine-digit `version_id` in the same query
  parameter. Rotating an organization's key reseals revisions too.
- Attachments (`attachments`, any file up to 512 MiB) are stored outside the
  database, in `<data_dir>/attachments/<id>`, by `api::attachment_store`. Each
  file has its own random key, wrapped by the organization's key with
  `attachment:` and the attachment id as associated data; the file is a list of
  length-prefixed chunks of up to 1 MiB, each sealed with
  `DataKey::seal_chunk`, whose associated data binds the file, the chunk's
  position and whether it is the last, so chunks cannot be reordered, swapped
  between files or cut off the end. Uploads stream to `<id>.part` without
  holding a database connection and are renamed into place in the transaction
  that records them; rotation only rewraps the per-file keys. Downloads stream,
  always as `application/octet-stream` with `Content-Disposition: attachment`,
  and are audited. At start `serve` removes files no row names.
- `related_items` links two items of one organization, stored once per pair
  (a unique index on the ordered pair) and shown on both. Items are named by
  type and id (`model::ItemType`: `password` and `location` so far), so the
  other kinds join it as they are built; `db::items` lists and looks up any of
  them alike, and `GET /organizations/{id}/items` is what the picker offers. A
  link is listed only to someone who may see its other end.
- Secrets that belong to no organization use **instance keys**, one per purpose, in
  `instance_keys`, wrapped with `papyrus:instance-key:<purpose>` as associated data.
  `serve` loads (or on first start creates) the `auth` and `organizations` keys with
  `db::instance_keys::load_or_create` and keeps them in `AppState`; the master key is
  dropped after that. A master key that does not unwrap a stored key stops
  startup with a message saying the key file does not match the database.
- Users' TOTP secrets are in `user_totp.secret_sealed`, sealed with the `auth` key
  and the user id as associated data. Recovery codes are stored only as SHA-256 of
  their normalized form, login challenge tokens only as SHA-256. No secret, code or
  `otpauth` URI is written to the audit log, traces or `Debug` output.

## Build and delivery

1. `bun` builds `src/web/app` into `src/web/app/dist`.
2. `cargo build --release --target x86_64-unknown-linux-musl` embeds `dist` with
   `rust-embed` and links a fully static binary. Debug builds do not embed: they
   proxy UI requests to the Vite dev server.
3. `ci/package.sh` wraps the binary into a `.deb` (cargo-deb) and an `.rpm`
   (cargo-generate-rpm), versioned from `VERSION`, and writes `SHA256SUMS`.
4. `install.sh` fetches the newest package, verifies its checksum, and hands it to
   `apt-get`/`dnf`. Package scripts own all install and upgrade behaviour.
