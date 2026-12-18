# SEC1: remediate the security review

Handoff for Claude Code, working in `quartzsystems/papyrus`. It fixes every finding
of the security review of commit `6c781f3` (2026-12-18). Commit this file as
`docs/SEC1.md` first.

Read `CLAUDE.md` and `docs/ARCHITECTURE.md` before starting. Everything in
`CLAUDE.md` applies: one-line commit messages as the configured git identity, the
license header, `cargo add` / `bun add`, `authz::authorize` in every handler, an
audit row in the same transaction as every mutation, and `just check` green before
every commit.

## How to work

- One commit per work item below, in the order given, pushed to `origin` as you go.
  Each commit includes its tests, its migration, `.sqlx/` (`just prepare`),
  `schema.d.ts` (`just gen-api`), its docs and a line under `## Unreleased` in
  `CHANGELOG.md`. Do not touch `VERSION`.
- New migrations start at `0017_`. They are forward-only; never edit `0001`–`0016`.
- Every item has an acceptance test listed. Write it so it fails before the change.
  Do not weaken or delete an existing test to get green; if one encodes the old
  behaviour, change it and say so in the final report.
- Update `docs/ARCHITECTURE.md` (and `docs/MFA.md`, `docs/INSTALL.md`,
  `config.example.toml` where relevant) in the same commit as the behaviour.
- If an item cannot be finished as written, stop that item, leave the tree green,
  and list it in the final report with the reason. Do not substitute a weaker fix
  silently.

## Order

| # | Item | Finding |
|---|---|---|
| 1 | Failed-login audit rows | M3 |
| 2 | Response headers and caching | M4 |
| 3 | Cookie prefix | L7 |
| 4 | Information leaks | L8 |
| 5 | Client address and the login limiter | H1, M1 |
| 6 | Changing and resetting passwords | H2, L6 |
| 7 | Role assignment | M2 |
| 8 | Sessions and reveal limits | L5 |
| 9 | Sealed notes and separated associated data | L1, L2 |
| 10 | Key rotation | L3 |
| 11 | Database TLS | L9 |
| 12 | Revealed values in the web app | L10 |
| 13 | Signed releases | L4 |

---

## 1. Failed-login audit rows (M3)

`routes/auth.rs` writes the raw `email` field into `auth.login_failed`. A password
typed into that field is stored in plaintext in an append-only table, and the
field has no length limit.

- Log the address only when `model::Email::parse` accepts it. Otherwise write
  `{ "email": null, "malformed": true }`.
- `LoginRequest`: reject an `email` longer than 254 bytes or a `password` longer
  than `authn::MAX_PASSWORD_BYTES` with `401 invalid_credentials` before any
  database or hashing work, and without an audit row beyond the one above.

**Test:** a login with `email: "MyS3cretPassw0rd!"` leaves no row containing that
string; a 100 KB `email` leaves a row under 200 bytes.

## 2. Response headers and caching (M4)

Add one layer in `server/papyrus/src/serve.rs` (so it covers the API and the
embedded UI) that sets, on every response that does not already carry the header:

- `Content-Security-Policy: default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'`
- `Strict-Transport-Security: max-age=31536000; includeSubDomains`
- `Referrer-Policy: no-referrer`
- `X-Content-Type-Options: nosniff`
- `X-Frame-Options: DENY`
- `Permissions-Policy: camera=(), microphone=(), geolocation=()`

And `Cache-Control: no-store` on every `/api/` response that sets no
`Cache-Control` of its own (avatars and logos keep theirs).

Build the web app and load every page under that CSP; fix what it blocks in the app
rather than loosening the policy. `'unsafe-inline'` is allowed for styles only
(Mantine). The debug Swagger page at `/api/docs` loads from a CDN: give that one
route its own policy, debug builds only.

**Test:** in `server/papyrus`, a request to `/`, to `/api/v1/health` and to an
authenticated JSON route each carry all six headers; the JSON route has `no-store`;
the avatar route keeps `immutable` and its `sandbox` policy.

## 3. Cookie prefix (L7)

Rename the session cookie to `__Host-papyrus_session` (it already has `Secure`,
`Path=/` and no `Domain`). The MFA cookie has a narrower `Path`, so it cannot take
`__Host-`: rename it `__Secure-papyrus_mfa`. On logout also clear the old
`papyrus_session` name. Existing sessions end at upgrade; say so in the changelog.

**Test:** the existing cookie tests, updated; a request carrying only the old
cookie name is `401`.

## 4. Information leaks (L8)

- `GET /api/v1/health` returns `{ "status": "ok" }` only. Add `version` and
  `build_id` to `SessionInfo` for signed-in users. Check `ci/install-test.sh`,
  `install.sh` and the web app for readers of the old fields and move them to
  `papyrus --version` or `SessionInfo`.
- Organization routes: where a route resolves an organization and the actor has no
  access to it, answer `404 No such organization`, as `routes/passwords.rs`
  `readable` does for passwords. `403` stays for "can see it, may not do this".
- `GET /users` and `GET /groups`: for an actor without access to all
  organizations, drop from each `organization_ids` the ids the actor cannot access.

**Test:** a user limited to one organization gets `404` for another one by id and
by short id, and sees no foreign organization id in `/users` or `/groups`.

## 5. Client address and the login limiter (H1, M1)

### Client address

`ClientIp` is the TCP peer. Behind the reverse proxy every request has the
proxy's address, so the per-IP limit is one bucket for the whole instance and
audit rows record the proxy.

- New config key `trusted_proxies` (`PAPYRUS_TRUSTED_PROXIES`, comma-separated):
  a list of addresses or CIDR ranges, default `["127.0.0.1", "::1"]`.
- When the peer is in that list, the client address is the right-most entry of
  `X-Forwarded-For` that is not itself a trusted proxy. When the peer is not in
  the list, ignore the header and use the peer. Malformed entries are skipped.
- Put the resolved address in a request extension once, in a middleware; `ClientIp`
  reads it. Sessions, challenges and audit rows then record the real client.
- `docs/INSTALL.md`: the proxy must set (not append client-supplied)
  `X-Forwarded-For`; give the nginx and Caddy lines.

### Limiter

The check runs before hashing and the failure is counted after it, so concurrent
guesses all pass. Each verification takes 19 MiB with nothing capping how many run.

- Replace `check` + `record_failure` with one call that checks and counts the
  attempt under the same lock, before hashing. A success gives the attempt back.
- Keys and limits per 15 minutes: per client address 30; per (address, e-mail)
  pair 5; per e-mail across all addresses 50. The last replaces today's flat 5 per
  e-mail, which lets anyone lock a known user out with five requests.
- Add `AppState.hashing: Arc<Semaphore>` sized to `available_parallelism()`. Every
  `hash_password`, `verify_password` and `dummy_verify` call in `api` takes a
  permit first, waiting at most 2 seconds, then answers
  `503 busy` with `Retry-After: 1`. Route all of them through one helper.

**Tests:** 25 concurrent wrong-password logins for one account: at most 5 return
`401`, the rest `429`. 30 failures from address A do not affect a correct login
from address B (drive the router with `ConnectInfo` and `X-Forwarded-For`).
A forged `X-Forwarded-For` from an untrusted peer is ignored. Unit tests for the
right-most-untrusted rule with IPv4, IPv6 and CIDR.

## 6. Changing and resetting passwords (H2, L6)

Nothing can change a sign-in password today, and whoever creates a user knows the
password for good.

### Schema (`0017`)

`users`: `password_changed_at timestamptz not null default now()`,
`password_change_required boolean not null default false`,
`password_expires_at timestamptz null`.

### Rules

- A password set by someone else (user creation, administrator reset, CLI reset)
  is temporary: `password_change_required = true` and `password_expires_at =
  now() + 7 days`. `papyrus admin create` is the exception: the administrator
  types their own password.
- Login with an expired temporary password is `401 invalid_credentials`, the same
  answer as a wrong one.
- While `password_change_required` is set, the session middleware lets through
  only `GET /me`, `POST /me/password` and `POST /auth/logout`, and answers
  everything else `403 password_change_required`. This gate comes before the MFA
  enrollment gate. `SessionInfo` gains `password_change_required`.

### Routes

- `POST /api/v1/me/password` `{ current_password, new_password, code? }`.
  `code` (TOTP or recovery code) is required when the user has MFA; reuse
  `reauthenticate` from `routes/mfa.rs`. Checks the policy, refuses a new password
  equal to the current one, clears the two flags, ends the user's other sessions
  and challenges, audits `user.password_changed`. New action `PasswordChangeOwn`.
- `POST /api/v1/users/{id}/password` `{ password }`: sets a temporary password.
  Needs `UserUpdate` on the target, `AdministratorManage` if the target is an
  administrator, and the rule from item 7. Refused for one's own account
  (`409 own_account`). Ends all of the target's sessions and challenges, audits
  `user.password_reset` (never the value). New action `UserPasswordReset`.
- CLI: `papyrus admin reset-password --email <address>`, prompting like
  `admin create`; sets a temporary password, audited with `"via": "cli"`.

### Web app

- Sign-in card: when `password_change_required`, a "Choose a new password" step
  before MFA enrollment, using the policy from `GET /password-policy`.
- User menu: "Change password" (current, new, repeat, and the code field when MFA
  is on).
- Admin user form: "Reset password" for other users, with the note that it is
  temporary and expires in 7 days. The create-user form gets the same note.
- The "Forgot password?" page keeps telling users to ask an administrator.

**Tests:** change with wrong current password, missing code, policy failure and
success (other sessions end, this one stays); a new user is gated until they change
it, then MFA enrollment follows if required; an expired temporary password does not
sign in; reset of an administrator by a manager is `403`; own reset is `409`; CLI
reset. Web tests for the three UI pieces.

## 7. Role assignment (M2)

A role with only `users.manage` can create a Manager account and sign in as it.

- An actor may give a role only if that role's permissions are a subset of the
  actor's own. Add an `Action::RoleAssign` decided in `authz` against the target
  role's permission set (extend `Resource` as needed; custom roles are loaded by
  the handler and passed in). Check it in user create and whenever user update
  changes the role.
- The same subset rule guards acting on an existing user: update, delete, MFA
  reset and password reset are refused when the target's current permissions
  exceed the actor's. Administrators pass everything, as now.
- Deleting a custom role with a `replacement`: the actor is always an
  administrator, so no change, but add the test.

**Tests:** a custom role with only `users.manage` gets `403` creating a manager,
editor or creator, and `201` for read-only and for its own role; it cannot edit,
delete or reset a manager; a manager can still create managers.

## 8. Sessions and reveal limits (L5)

- `sessions.last_seen_at` (`0018`). `find_active` also requires
  `last_seen_at > now() - idle`, and bumps it when it is more than a minute old.
  The idle timeout is `idle_timeout_minutes` in the `security` settings row,
  default 30, allowed 5 to 720; the 12-hour absolute limit stays. Add it to the
  settings route and the Admin settings page.
- `GET /api/v1/me/sessions` (id, created, last seen, address, user agent, whether
  it is this one) and `DELETE /api/v1/me/sessions/{id}`, audited
  `auth.session_revoked`. A "Sessions" list in the user menu's account page.
- Reveal and one-time-code: at most 60 per user per minute across both, in memory
  like the login limiter. Beyond that `429`, and one `password.reveal_throttled`
  audit row per user per window.

Not in this handoff: asking for the password or a code again before each reveal.
That is a product decision for Cody; note it as open in the final report.

**Tests:** a session idle past the timeout is `401`; activity keeps it alive up to
12 hours; revoking another session ends it and cannot touch someone else's; the
61st reveal in a minute is `429` with exactly one throttle row.

## 9. Sealed notes and separated associated data (L1, L2)

Notes are stored in plaintext, and a password's value and TOTP secret are sealed
with the same associated data (the password id), so the two columns can be swapped.

- `0019`: `passwords.notes_sealed bytea null`. The plaintext `notes` column stays
  for this release and is emptied by the backfill; a later release drops it.
- Associated data becomes `password:` / `otp:` / `notes:` followed by the 16 id
  bytes. Put the three constructors in one place in `db::passwords`.
- Backfill in `papyrus serve`, after the instance keys load and before the
  listener binds, one transaction per organization, idempotent:
  for each password, open `password_sealed` and `otp_sealed` with the new
  associated data, else with the old one and reseal; seal a non-empty `notes` into
  `notes_sealed` and set `notes = ''`. A value that opens with neither stops
  startup with the password id in the message. Log counts, never values.
- Handlers use only the new associated data. `GET /passwords/{id}` opens the notes;
  lists never include them; the audit log still says only that notes changed.
- Usernames and URLs stay in plaintext so lists can show and sort them. Say so in
  `docs/ARCHITECTURE.md` under Secrets.

**Tests:** a database seeded in the old format (old associated data, plaintext
notes) is fully converted by the backfill and a second run changes nothing;
swapping `password_sealed` and `otp_sealed` in a row makes both reveal and
one-time-code fail; `select notes` is empty after a write.

## 10. Key rotation (L3)

New `papyrus keys` commands. Each refuses to run while `papyrus.service` is
active (reuse the check and exit code 5 from `db_cmd.rs`), runs in one
transaction, verifies by reopening what it wrote before committing, and writes an
audit row with `"via": "cli"` and counts only.

- `papyrus keys rotate-master --new-key-file <path>`: creates the new key file
  (mode 0600, refuses to overwrite), rewraps every `instance_keys` row with it,
  and prints the two steps left to the operator: point `master_key_file` at it
  and back it up. The old file is not deleted.
- `papyrus keys rotate-instance --purpose auth|organizations`: a new instance key;
  `auth` reseals every `user_totp.secret_sealed`, `organizations` rewraps every
  `organization_keys` row.
- `papyrus keys rotate-organization --organization <id or short id>`: a new data
  key; reseals that organization's password values, TOTP secrets and notes.

Document the procedure and when to use each in `docs/INSTALL.md`.

**Tests:** after each rotation everything still opens through the API paths, and
the old key no longer opens anything it was replaced for; a failure midway leaves
the database unchanged.

## 11. Database TLS (L9)

At startup of `serve` and `migrate`, when the database host is not local
(`db::maintenance` already has `is_local_host`) and the URL's `sslmode` is weaker
than `verify-full`, log one `error`-level line naming the host and the fix
(`?sslmode=verify-full`, with `sslrootcert` for a private CA). Do not refuse to
start: existing installs must keep working. Document it next to `database_url` in
`config.example.toml` and in `docs/INSTALL.md`.

**Test:** unit test of the decision for local, remote-without, remote-`require`
and remote-`verify-full` URLs.

## 12. Revealed values in the web app (L10)

- A shown password or one-time code hides itself after 30 seconds, and when the
  tab is hidden or the page is left.
- 30 seconds after a copy, clear the clipboard if it still holds the copied value
  (`navigator.clipboard.readText`, then `writeText("")`). If reading is not
  permitted, do nothing; never overwrite a clipboard that could not be compared.

**Tests:** fake timers for the auto-hide; a mocked clipboard for the three cases
(same value, changed value, read refused).

## 13. Signed releases (L4)

`install.sh` checks the package against `SHA256SUMS` from the same release, which
does not detect a tampered release.

Cody's part, before this item: create a signing key, add the private key and its
passphrase as the repository secrets `RELEASE_SIGNING_KEY` and
`RELEASE_SIGNING_PASSPHRASE`, and commit the armored public key as
`src/packaging/release-signing-key.asc`. If that file is not in the repository
when you reach this item, skip the item and report it as waiting on Cody.

- `release.yml` `publish`: import the key, write a detached armored signature
  `SHA256SUMS.asc`, verify it against the committed public key, publish it as a
  release asset. The key is used in that job only.
- `install.sh` and `uninstall.sh` carry the public key inline (`ci/package.sh`
  fails if the inline copy differs from the committed file). `install.sh` fetches
  `SHA256SUMS.asc` and verifies `SHA256SUMS` with `gpgv` against a temporary
  keyring made from the inline key, before reading any checksum. No signature, a
  bad one or no `gpgv` is a hard stop: "nothing was installed". No flag disables it
  except `PAPYRUS_RELEASE_BASE` set together with `PAPYRUS_INSECURE_SKIP_SIGNATURE=1`,
  which `ci/install-test.sh` uses for locally built packages and prints a warning.
- `ci/install-test.sh`: one case with a valid test signature, one with a tampered
  `SHA256SUMS` that must fail.
- `docs/INSTALL.md` and `docs/releasing.md`: how to verify by hand, and how to
  replace the key.

---

## Final report

When done, reply with: the commits by item; any existing test whose expectation
changed and why; anything skipped or left open (at least the reveal
re-authentication decision from item 8, and item 13 if the key was missing); and
anything you found along the way that this handoff did not cover.
