# HANDOFF MFA: TOTP multi-factor authentication (backend)

Commit this file as `docs/MFA.md`. `CLAUDE.md` applies in full (git rules, license
header, `cargo add`, `just check` before every commit, `authz::authorize` in every
handler, an audit row in the same transaction as every mutation, `just prepare` and
`just gen-api` after changes).

Written against `main` at "Add roles, custom roles and groups with organization
access". If the code has moved on, adapt to what is there and say what differed.

> **Changed after hand-off** (agreed with Cody when work started): the UI is built
> in the same piece of work after all, and the instance security settings also
> carry a password policy. See section 17. Sections 1 and 9 are superseded where
> they say "no UI".

## 1. Goal and scope

Add TOTP as a second sign-in factor, server side only:

- TOTP enrollment, confirmation, disabling and recovery codes for the signed-in user.
- A two-step sign-in for users who have it enabled.
- An administrator reset, an instance-wide "require MFA" policy, and a CLI reset.
- Database, API, CLI, OpenAPI, tests and docs.

**No UI.** Do not add or change any page, component, route or form in
`src/web/app`. Cody builds the screens himself. The only web changes allowed are in
section 9: regenerate the schema and keep the app compiling and its tests passing.

A user without MFA must sign in exactly as today, with the same request and the same
`200` response, so the current web app keeps working untouched.

## 2. What exists today (verified in the repo)

- `POST /api/v1/auth/login` (`routes/auth.rs`) checks the password, creates a row in
  `sessions`, sets the `__Host-papyrus_session` cookie and returns `SessionInfo`.
- `session::require_session` guards every protected route and enforces CSRF.
- `rate_limit::LoginLimiter` counts failed logins in memory per IP (30) and per e-mail
  (5) in 15-minute windows.
- `vault` has `MasterKey` (wraps data keys) and `DataKey` (seals values). The master
  key is loaded and validated in `serve.rs` and then **discarded**; nothing stores a
  data key yet and `AppState` holds only the pool and the limiter.
- `authn` has password hashing, session tokens and CSRF tokens. No TOTP.
- `serve.rs` purges expired sessions periodically (`db::sessions::delete_expired`).
- `papyrus db wipe` drops every object generically, so new tables need no change there.

## 3. Design decisions (settled; do not revisit without a concrete reason)

| Topic | Decision |
|---|---|
| Algorithm | RFC 6238: HMAC-SHA-1, 6 digits, 30-second step. The only combination every authenticator app supports |
| Secret | 20 random bytes from the OS RNG, shown to the user as unpadded base32 |
| Clock drift | Accept the current step and one step either side |
| Replay | A step number at or below the last accepted one is rejected, even if the code is right |
| Secret at rest | Sealed with a new instance-level `DataKey`, associated data = the user id. Never stored or logged in plain text |
| Recovery codes | 10 per user, 80 bits each, shown once, stored as SHA-256, single use |
| Pending sign-in | A separate `login_challenges` row and cookie, not a `sessions` row. A half-signed-in user holds nothing `require_session` accepts |
| Enrollment state | An unconfirmed row in `user_totp`. MFA is on only after one valid code confirms it |
| Sensitive changes | Enrolling, disabling and regenerating codes all require the current password again |

## 4. Crates and where code goes

- `src/security/authn`: new module `totp` (pure, no I/O, no clock of its own) and
  `recovery`.
  - `totp::Secret::generate()`, `to_base32()`, `from_bytes()`; `Zeroizing`, redacted
    `Debug`.
  - `totp::otpauth_uri(secret, issuer, account)` producing
    `otpauth://totp/Papyrus:<email>?secret=…&issuer=Papyrus&algorithm=SHA1&digits=6&period=30`
    with the label and parameters percent-encoded.
  - `totp::verify(secret, code, now_unix, last_used_step) -> Option<u64>`: returns the
    matched step. Takes the time as a parameter so tests control it. Compares in
    constant time (`subtle`). Rejects anything that is not exactly six ASCII digits
    after trimming and removing inner spaces.
  - `recovery::generate() -> (display, hash)`, `recovery::normalize(input)`,
    `recovery::hash(normalized)`. Display format `XXXX-XXXX-XXXX-XXXX` in Crockford
    base32; normalizing uppercases, drops spaces and dashes, and maps `O→0`, `I/L→1`.
  - Prefer the `totp-rs` crate for the HOTP/TOTP arithmetic if it passes `just check`
    (`cargo deny`) and builds for the musl target; otherwise implement it over the
    RustCrypto `hmac` and `sha1` crates. Either way the RFC 6238 Appendix B SHA-1 test
    vectors are unit tests.
- `src/security/vault`: add instance keys (section 5). Update the module docs, which
  currently describe only per-organization keys.
- `src/security/authz`: new actions (section 7).
- `src/database/db`: new modules `mfa.rs` (TOTP, recovery codes, challenges),
  `instance_keys.rs`, `settings.rs`.
- `src/server/api`: `routes/mfa.rs`, `routes/settings.rs`, changes to
  `routes/auth.rs`, `routes/users.rs`, `session.rs`, `views.rs`, `lib.rs`.
- `src/server/papyrus`: `serve.rs`, `admin.rs`.

## 5. Instance key

TOTP secrets belong to users, not organizations, so they need a key that is not
per-organization.

- Migration: `instance_keys (purpose text primary key, wrapped_key bytea not null,
  created_at timestamptz not null default now())`.
- `vault`: `MasterKey::wrap`/`unwrap_key` are reused with associated data
  `papyrus:instance-key:<purpose>`.
- `db::instance_keys::load_or_create(pool, master, "auth")`: reads the row; if absent,
  generates a `DataKey`, wraps it and inserts with `on conflict do nothing`, then reads
  back, so two processes starting together agree on one key.
- `serve.rs` keeps the master key instead of dropping it, calls `load_or_create`, and
  passes the result into `AppState`. If unwrapping fails (the key file does not match
  this database) startup fails with a message that says exactly that.
- `AppState` gains `auth_key: Arc<vault::DataKey>`; `AppState::new` takes it. Update
  `tests/common` to pass a freshly generated key.
- Only `serve` and the CLI reset need the database for MFA; `papyrus admin reset-mfa`
  deletes rows and needs no key.

## 6. Schema

One migration per concern, next free numbers, forward-only, with the license header.

```
user_totp
  user_id         uuid primary key references users (id)
  secret_sealed   bytea not null
  confirmed_at    timestamptz null          -- null = enrollment not finished
  last_used_step  bigint null
  failed_attempts integer not null default 0
  locked_until    timestamptz null
  created_at, updated_at (+ the shared set_updated_at trigger)

user_recovery_codes
  id         uuid primary key
  user_id    uuid not null references users (id)
  code_hash  bytea not null
  used_at    timestamptz null
  created_at timestamptz not null default now()
  unique (code_hash); index (user_id)

login_challenges
  id          uuid primary key
  token_hash  bytea not null unique
  user_id     uuid not null references users (id)
  ip          inet null
  user_agent  text null
  attempts    integer not null default 0
  expires_at  timestamptz not null
  created_at  timestamptz not null default now()

settings
  key        text primary key
  value      jsonb not null
  updated_at timestamptz not null default now()
```

- "MFA enabled" means a `user_totp` row with `confirmed_at is not null`. Derive it in
  queries; do not add a boolean to `users`.
- An unconfirmed `user_totp` row older than 10 minutes is treated as absent and is
  replaced by a new enrollment.
- `settings` holds one key for now, `security`, with value `{"require_mfa": false}`.
  A missing row means the defaults.
- Extend the periodic purge in `serve.rs` to delete expired `login_challenges`.
- Archiving a user (the existing delete) also deletes their `user_totp`,
  `user_recovery_codes` and `login_challenges` rows in the same transaction.

## 7. API

All paths are under `/api/v1`. Every new handler has `#[utoipa::path]` with every
status it can return, registered in `lib.rs`. Request types that carry a password,
code or secret get a hand-written `Debug` that omits it, as `LoginRequest` does.

### Sign-in

**`POST /auth/login`** (changed)

- Wrong password, unknown user, rate limit: unchanged.
- Correct password, MFA not enabled: unchanged. `200` + `SessionInfo` + session cookie.
- Correct password, MFA enabled: **`202`** + `MfaChallenge`, no session. Sets cookie
  `__Secure-papyrus_mfa` (`HttpOnly; Secure; SameSite=Strict; Path=/api/v1/auth/mfa;
  Max-Age=300`) holding a random token whose SHA-256 is stored in `login_challenges`.
  Any earlier challenge for that user is deleted. `users.last_login_at` and the
  `auth.login` audit row are **not** written yet; write `auth.mfa_challenge` instead.

```
MfaChallenge { mfa_required: true, methods: ["totp", "recovery_code"], expires_at }
```

**`POST /auth/mfa/verify`** (new, public route, needs the `__Secure-papyrus_mfa` cookie)

Body: exactly one of `code` (TOTP) or `recovery_code`. Both or neither is `400`.

- Success: delete the challenge, create the session exactly as password login does
  today (extract the shared part of `login` into one function; do not duplicate it),
  record the login, write `auth.login` with detail `{"mfa": "totp"}` or
  `{"mfa": "recovery_code"}`, set the session cookie, clear `__Secure-papyrus_mfa`. `200` +
  `SessionInfo`. A used recovery code is marked `used_at` in the same transaction and
  also writes `mfa.recovery_code_used`.
- Wrong code: `401` code `mfa_invalid_code`. Increments `login_challenges.attempts`
  and `user_totp.failed_attempts`, counts as a failure in `LoginLimiter` for the IP and
  the user's e-mail, writes `auth.mfa_failed`.
- 5 wrong codes on one challenge: the challenge is deleted; the user must enter the
  password again. Same `401` body as a wrong code.
- 10 consecutive wrong codes for a user (across challenges): set `locked_until` to
  15 minutes ahead. While locked, verification returns `429` with `Retry-After`
  without checking the code. A success resets `failed_attempts` to 0.
- No cookie, unknown or expired challenge: `401` code `mfa_challenge_expired`.
- Replay protection is one statement: update `last_used_step` only where it is null
  or lower than the matched step, and treat zero rows affected as a wrong code.
- The response to a wrong TOTP code and a wrong recovery code is identical.

### Own account (protected: session + CSRF)

| Method and path | Body | Result |
|---|---|---|
| `GET /me/mfa` | | `MfaStatus` |
| `POST /me/mfa/totp/enroll` | `{ password }` | `200 TotpEnrollment` |
| `POST /me/mfa/totp/confirm` | `{ code }` | `200 RecoveryCodes` |
| `POST /me/mfa/totp/disable` | `{ password, code }` | `204` |
| `POST /me/mfa/recovery-codes` | `{ password, code }` | `200 RecoveryCodes` |

```
MfaStatus       { totp_enabled, enabled_at (nullable), recovery_codes_remaining, required }
TotpEnrollment  { secret, otpauth_uri, expires_at }
RecoveryCodes   { recovery_codes: [string; 10] }
```

- `enroll`: wrong password is `401 invalid_credentials` (and counts in the limiter).
  Already enabled is `409 mfa_already_enabled`. Otherwise replace any unconfirmed row
  and return the secret. The server does not render a QR image; the UI draws one from
  `otpauth_uri`.
- `confirm`: no pending enrollment or it expired is `409 mfa_no_pending_enrollment`.
  Wrong code is `422 mfa_invalid_code`. On success set `confirmed_at` and
  `last_used_step`, generate the recovery codes, and end the user's **other**
  sessions (keep the current one). This is the only time the codes are returned.
- `disable` and `recovery-codes`: `code` accepts a TOTP code or a recovery code.
  Wrong password `401`, wrong code `422 mfa_invalid_code`, not enabled
  `409 mfa_not_enabled`. `disable` deletes the TOTP row and all recovery codes, and is
  refused with `409 mfa_required_by_policy` while the instance requires MFA.
  `recovery-codes` replaces all codes with ten new ones.
- Password checks run in `spawn_blocking` like login does.

### Administration (protected)

**`POST /users/{id}/mfa/reset`** → `204`

- Authorization: new `Action::UserMfaReset` on `Resource::User(id)`, allowed with
  `Permission::UsersManage`; when the target is an administrator also check
  `AdministratorManage`, the same pattern `users::update` uses. Resetting your own is
  refused (`409`); use `disable`.
- Deletes the target's TOTP row, recovery codes and challenges, and ends **all** of
  their sessions. `404` for an unknown or archived user; `204` even if they had no MFA.

**`GET /settings/security`** → `SecuritySettings { require_mfa }`
**`PUT /settings/security`** body `SecuritySettings` → `200 SecuritySettings`

- New `Action::SettingsRead` and `Action::SettingsUpdate` on `Resource::Instance`,
  both requiring `Permission::SettingsManage`.

### Changed views

- `UserView` gains `mfa_enabled: bool` (required). Every query that builds a user,
  including `sessions::find_active` and the `user_row!` macro's inputs, must supply it.
- `SessionInfo` gains `mfa_enrollment_required: bool`: true when the policy is on and
  this user has no confirmed TOTP.

### Policy enforcement

When `require_mfa` is on and the session's user has no MFA, `require_session` lets
through only `GET /me`, `GET /me/mfa`, `POST /me/mfa/totp/enroll`,
`POST /me/mfa/totp/confirm` and `POST /auth/logout`. Every other protected route
returns `403` code `mfa_enrollment_required`. Keep the allowed list in one constant
beside the middleware. Read the setting once per request in the query that already
loads the session, not with a second round trip.

(SEC1 item 6 added a gate before this one: a user who must replace a temporary
password gets `403 password_change_required` on every route but `GET /me`,
`POST /me/password`, `GET /password-policy` and `POST /auth/logout`, so they choose a
password first and then enroll.)

### Authorization actions to add

`MfaRead`, `MfaManage` on `Resource::User(self)` (own account only, any role),
`UserMfaReset`, `SettingsRead`, `SettingsUpdate`. Add unit tests in `authz` for each.

## 8. CLI

`papyrus admin reset-mfa --email <address>`: break-glass for a locked-out account.
Deletes that user's TOTP row, recovery codes and challenges and ends their sessions,
in one transaction with an audit row (`mfa.reset`, detail `{"via": "cli"}`, no actor).
Unknown e-mail is an error with a non-zero exit. It does not need the master key.

## 9. Web app: the only permitted changes

- Run `just gen-api`; commit the regenerated `schema.d.ts`.
- Fix whatever stops compiling or fails in tests because of the new types (for
  example test fixtures that build a user now need `mfa_enabled`, and session fixtures
  need `mfa_enrollment_required`).
- In `auth/login.ts`, a `202` must not be treated as a signed-in session. Throw
  `new LoginError("mfa_required")` (add the variant) so the type system forces the
  future UI to handle it. Do not add a message, a screen or a second step for it.
- Nothing else. No new files under `src/web/app/src` except test fixture updates.

## 10. Audit

Actions: `auth.mfa_challenge`, `auth.mfa_failed`, `auth.login` (now with `mfa` in the
detail when used), `mfa.totp_enroll_started`, `mfa.totp_enabled`, `mfa.totp_disabled`,
`mfa.recovery_codes_regenerated`, `mfa.recovery_code_used`, `mfa.reset`,
`settings.update` (detail holds the old and new values).

Never put a code, a recovery code, a secret or an `otpauth` URI in the audit log, a
trace, an error message or a `Debug` output.

## 11. Tests

Unit (`authn`):

- RFC 6238 SHA-1 vectors; the ±1 window; a code two steps old fails; replay of the
  same step fails; non-digit, short and long input fail; the URI is well-formed with an
  e-mail containing `+` and `@`.
- Recovery codes: 10 distinct, normalization accepts lower case, spaces, dashes and
  the `O/I/L` substitutions.

Unit (`vault`): an instance key wrapped for purpose `auth` does not unwrap for another
purpose or under another master key.

API (`src/server/api/tests/mfa.rs`, generating real codes from the returned secret):

- A user without MFA signs in with `200` exactly as before.
- Enroll needs the right password; confirm with a wrong code fails and with a right
  code enables MFA, returns 10 codes and ends the user's other sessions.
- Login then returns `202` with no session cookie, and the `__Secure-papyrus_mfa` cookie alone
  is rejected by a protected route.
- Verify with a valid code returns `200`, sets the session, and the same code used
  again in a new challenge is refused.
- Verify with a recovery code works once and never again; the remaining count drops.
- Five wrong codes kill the challenge; ten lock the user and return `429`.
- An expired challenge is refused.
- Disable needs password and code, and is refused while the policy is on.
- Admin reset: allowed for a user manager on a non-admin, refused on an administrator
  without `AdministratorManage`, refused on oneself, and ends the target's sessions.
- Policy on: a user without MFA gets `mfa_enrollment_required: true`, `403` on
  `/organizations`, and can still reach the enrollment routes and log out.
- Settings routes need `SettingsManage`.
- `UserView.mfa_enabled` is correct in `GET /users`.
- No response body or audit row contains the secret or a code after enrollment.
- Startup helper: `load_or_create` called twice returns the same key; with a different
  master key it fails.

CLI: `admin reset-mfa` clears MFA and writes the audit row.

## 12. Docs

- `docs/ARCHITECTURE.md`: the two-step sign-in, the instance key, where secrets live.
- `docs/INSTALL.md`: the host clock must be synchronized (NTP), and how to use
  `papyrus admin reset-mfa`.
- `CHANGELOG.md`: an entry under `Unreleased`. `VERSION` stays as it is.
- `CLAUDE.md` layout line for `authn`: add TOTP and recovery codes.

## 13. Order of work and commit points

1. `authn::totp` and `authn::recovery` with unit tests
2. Instance keys: migration, `vault` docs and test, `db::instance_keys`, `AppState`,
   `serve.rs`, test harness
3. MFA and settings migrations; `db::mfa`, `db::settings`; `mfa_enabled` through the
   user queries and `UserView`
4. `authz` actions with tests
5. Own-account routes (`/me/mfa…`)
6. Two-step sign-in: `login` returning `202`, `/auth/mfa/verify`, limits and lockout,
   challenge purge
7. Admin reset, settings routes, policy enforcement in `require_session`
8. `papyrus admin reset-mfa`
9. `just gen-api`, the minimal web fixes of section 9
10. Docs and changelog

## 14. Acceptance

- `just check` passes and `ci.yml` is green on the pushed branch.
- With no user enrolled, the web app signs in and behaves exactly as before.
- Using only `curl` against a running server: enroll, add the secret to a real
  authenticator app, confirm, sign out, sign in with password then code.
- `select * from user_totp` shows no readable secret, and `user_recovery_codes` holds
  only hashes.
- Starting the server with a different `master.key` against the same database fails at
  startup with a clear message.
- `git diff --stat` for `src/web/app/src` shows only `api/schema.d.ts`,
  `auth/login.ts` and test fixtures.

## 15. Out of scope

Any UI. WebAuthn and passkeys, SMS or e-mail codes, "remember this device", per-role
or per-group MFA policy, password change and reset flows, API keys, SSO.

## 16. Assumptions (flag if wrong)

| Decision | Value |
|---|---|
| Sign-in with MFA | `202` + `__Secure-papyrus_mfa` cookie, then `/auth/mfa/verify` |
| QR code | Drawn by the UI from `otpauth_uri`; the server returns no image |
| Policy | One instance-wide `require_mfa` switch, enforced server side |
| Admin reset permission | `UsersManage`, plus `AdministratorManage` for administrators |
| Lockout | 5 tries per challenge; 10 in a row locks code entry for 15 minutes |

## 17. Changes agreed after hand-off

- **UI is in scope.** Admin / Settings becomes a page with tabs; its Security tab
  turns the MFA requirement on and off and sets the password policy. The user edit
  page can reset a user's MFA. The sign-in card asks for the code (or a recovery
  code) after the password, and when the instance requires MFA of a user who has
  none, it walks them through enrollment on the same card: QR code, the secret
  under it, a six-digit confirmation, then the recovery codes. The acceptance item
  about `git diff --stat` for `src/web/app/src` no longer applies.
- **Password policy.** `settings.security` also holds `password_policy`
  (`min_length`, `require_uppercase`, `require_lowercase`, `require_digit`,
  `require_symbol`). Defaults keep today's rule (12 characters, nothing else).
  The policy applies to new passwords: users created through the API and the
  CLI. `authn` keeps only the absolute bounds (8 characters to 1024 bytes).
  `GET /password-policy` lets any signed-in user read it, so forms can show the
  rule before submitting.
- **TOTP for stored passwords.** `authn::totp` also parses base32 secrets and
  generates codes, so the organization Passwords feature can show codes for the
  TOTP secrets kept with a password (built: `POST /passwords/{id}/otp`).
