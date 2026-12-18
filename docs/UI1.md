# HANDOFF UI1: login page, application header, uninstall script, README

Commit this file as `docs/UI1.md`. It builds on `docs/M0.md`; everything there still
applies unless this file says otherwise (git rules, license header, layout, `VERSION`,
bun, no guessed versions, `just check` before every commit).

## 1. Goal

Replace the blank placeholder with the first real UI:

1. A login page.
2. After login, an application frame with a header across the top: the product name on
   the left, three tabs (Dashboard, Organizations, Admin), and the signed-in user on
   the right.
3. Three placeholder pages behind the tabs.
4. An uninstall script (section 7).
5. A basic `README.md` (section 8).

Nothing else. No organization list, no dashboard widgets, no admin screens. Those come
in later handoffs and need the frame built here.

## 2. Before starting

- Confirm M0 is complete: `just check` passes and the M0 acceptance list holds. If
  anything is missing, stop and report it rather than building on top.
- Read the existing auth endpoints in `src/server/api` and use them as they are. Do not
  rename or reshape login, logout or `me` beyond what section 4 asks.

## 3. Frontend stack

This lifts M0's restriction on frontend dependencies. Add, with `bun add` in
`src/web/app/`:

| Purpose | Package |
|---|---|
| Components | `@mantine/core`, `@mantine/hooks` |
| Forms | `@mantine/form` |
| Icons | `@tabler/icons-react` |
| Routing | `@tanstack/react-router` (file-based routes, with its Vite plugin) |
| Server state | `@tanstack/react-query` |
| Mantine's PostCSS setup | `postcss`, `postcss-preset-mantine`, `postcss-simple-vars` (dev) |
| Tests | `vitest`, `@testing-library/react`, `@testing-library/user-event`, `jsdom` (dev) |

Follow Mantine's current Vite setup guide for the provider, the stylesheet import and
the PostCSS config. Do not add Tailwind, Sass, another component library, a CSS-in-JS
runtime, or a global state library.

Rules:

- Styling is Mantine props and theme first, CSS modules (`*.module.css`) where a
  component needs its own rules. No inline hex colors or pixel font sizes in
  components; use theme values and Mantine CSS variables.
- The whole theme lives in `src/web/app/src/theme.ts`. For now it is Mantine's default
  theme with the dark color scheme forced (`defaultColorScheme="dark"`, no toggle).
  Do not design a palette or pick brand colors; that is a later decision.
- No web fonts and nothing loaded from a CDN. Installs may be air-gapped. Use Mantine's
  default system font stack.
- All server state goes through TanStack Query using the generated `openapi-fetch`
  client. No ad hoc `fetch`.
- This is an original interface. Do not copy any other product's logo, names, icons
  or wording.

Frontend layout, keeping similar things together:

```
src/web/app/src/
├── main.tsx
├── theme.ts
├── api/            # schema.d.ts (generated), client.ts, query keys
├── auth/           # session query, login/logout mutations, permission helper, guards
├── layout/         # AppFrame, Header, HeaderTabs, UserMenu
├── routes/         # file routes: login, _app (frame), dashboard, organizations, admin
└── components/     # shared small pieces (PagePlaceholder, etc.)
```

## 4. Backend changes

Keep these small; they exist only to support the header.

- **Name.** A user has `first_name` and `last_name`, two separate columns, both
  `text not null`. There is no stored `full_name`. Add them in a new forward-only
  migration (backfill existing rows: `first_name` from the email's local part,
  `last_name` empty), add required `--first-name` and `--last-name` to
  `papyrus admin create`, and include both in the user model. Trim whitespace;
  `first_name` must be non-empty.
- **`me` response.** Must return at least `id`, `email`, `first_name`, `last_name` and
  `role`. Annotate it so the generated TypeScript types carry all five as non-optional.
- **Roles.** M0 has `admin` and `member`. Do not add roles or a permissions table.
- **Admin enforcement.** Add `GET /api/v1/admin/ping`, which returns 204 for an admin
  and 403 problem+json for anyone else, going through `authz::authorize`. Hiding the
  tab is cosmetic; this proves the server is the real gate and gives the Admin page
  something to call.
- Regenerate `schema.d.ts` with `just gen-api`.

## 5. Behavior

### Session

- On load the app requests `me`. While it is pending, show a centered loader, not the
  login page and not the frame (no flash of either).
- 200: the user is signed in. 401: the user is signed out.
- Any API call that returns 401 while the user is in the app clears the query cache
  and sends them to `/login?redirect=<current path>`.
- Mutating requests carry the CSRF token the way M0's API expects, attached in one
  place (client middleware), not per call.

### Routes

| Path | Signed out | Signed in |
|---|---|---|
| `/login` | Login page | Redirect to `/dashboard` |
| `/` | Redirect to `/login` | Redirect to `/dashboard` |
| `/dashboard` | Redirect to `/login?redirect=…` | Placeholder page |
| `/organizations` | Same | Placeholder page |
| `/admin` | Same | Placeholder for admins; "not authorized" page for others |
| anything else | Redirect to `/login` | "Page not found" inside the frame |

The `redirect` parameter is honored only if it is a same-origin path beginning with a
single `/`. Anything else is ignored and the user lands on `/dashboard`.

### Login page

- Centered card on an otherwise empty page: the name "Papyrus" as a heading, an Email
  field, a Password field (Mantine `PasswordInput` with its visibility toggle), and a
  "Sign in" button.
- No "remember me", no "forgot password", no sign-up link, no SSO buttons. None of
  those exist yet.
- Validation with `@mantine/form`: email is required and well-formed, password is
  required. Errors appear under the field on submit.
- While the request runs, the button shows its loading state and the fields are
  disabled. Enter submits.
- Failure messages, shown in an alert above the fields:
  - 401: "Incorrect email or password." Never say which one was wrong.
  - 429: "Too many attempts. Try again in a few minutes."
  - Network or 5xx: "Could not reach the server. Try again."
- On failure the password field is cleared and focused; the email is kept.
- On success, refetch `me` and navigate to the validated `redirect` or `/dashboard`.
- Email has `autocomplete="username"`, password `autocomplete="current-password"`,
  and the email field is focused on load.

### Header

Built with Mantine `AppShell`. A single bar across the full width, fixed at the top,
about 56px tall, with a bottom border. Page content sits below it in a centered
container.

Left to right:

1. **Brand.** The text "Papyrus" as a wordmark (no logo image yet). It links to
   `/dashboard`. Keep it in its own `Brand` component so a logo can replace it later.
2. **Tabs.** Dashboard, Organizations, Admin, in that order, directly after the brand.
   They are router links, not buttons. The tab for the current route is visibly active
   (a distinct background the full height of the bar) and carries
   `aria-current="page"`. A nested route such as `/organizations/123` keeps
   Organizations active.
3. **Spacer.**
4. **User.** At the far right: a person icon (`IconUser`) followed by the user's full
   name, which is `first_name` and `last_name` joined by a space. Build it in one
   helper, `displayName(user)` in `auth/`, used everywhere a name is shown. It is a button that opens a menu with one item, "Sign out". Signing out calls
   the logout endpoint, clears the query cache and goes to `/login`.

Tab visibility:

- Dashboard and Organizations: every signed-in user.
- Admin: only when the user may access administration.
- That decision is made in exactly one place, `auth/permissions.ts`, as
  `can(user, "admin.access")`, which for now returns `user.role === "admin"`. The
  header, the route guard and anything later all call `can`; nothing compares
  `role` directly. Tabs are declared as a list of `{ label, to, requires? }` so adding
  one is a single line.

Narrow screens: the bar must not overflow or wrap. Below Mantine's `sm` breakpoint the
user's name is hidden and only the icon remains (the name is still available to screen
readers and shown at the top of the menu). The three tabs stay visible.

### Placeholder pages

Each is a page title and one line of muted text saying the section is not built yet.
The Admin page additionally calls `GET /api/v1/admin/ping` and shows whether the
server accepted it, as a check that both sides agree.

Set `document.title` per route: "Sign in · Papyrus", "Dashboard · Papyrus", and so on.

## 6. Accessibility

- Every input has a visible label. Errors are associated with their field.
- The header is a `<header>` with the tabs inside a `<nav aria-label="Main">`.
- Everything is reachable and operable by keyboard, with a visible focus ring.
- The user button has an accessible name that includes the full name.

## 7. Uninstall script (`uninstall.sh`)

At the repository root beside `install.sh`, published as a release asset and listed in
`SHA256SUMS`, with the same conventions: bash, `set -euo pipefail`, shellcheck clean,
license header, body in a `main` function called on the last line, needs root.

```
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash -s -- --delete-data
```

**Default (no flags): remove the software, keep the data.**

- Stop and disable `papyrus.service`.
- Remove the package with the system's package manager (`apt-get remove` or
  `dnf remove`; `yum` as fallback), then `systemctl daemon-reload`.
- Leave `/etc/papyrus` (including `master.key`), `/var/lib/papyrus`, the `papyrus`
  system user and the database untouched, and say so, listing what was kept and how
  to remove it. Reinstalling afterwards must bring everything back as it was.
- If Papyrus is not installed, say so and exit 0.

**`--delete-data`: remove everything, including the database.**

- Before anything is removed, print exactly what will be deleted, naming the database
  and its host (never the password), and require the user to type `delete` to
  continue. When the script is piped in, read the answer from `/dev/tty`. With no
  terminal available, refuse unless `--yes` is also given. `--yes` skips the prompt.
- Then, in this order:
  1. Stop and disable the service.
  2. Drop the database while the binary and config still exist (details below). If
     this fails, **stop here**: nothing else has been deleted, the config and key are
     intact, and the message says why and how to retry.
  3. Remove the package (`apt-get purge` on Debian-family).
  4. Delete `/etc/papyrus` including `master.key`, and `/var/lib/papyrus`.
  5. Remove the `papyrus` system user and group.
- End with a summary of what was removed.

Dropping the database, tried in order until one succeeds:

1. `papyrus db drop --yes`: connects with the configured credentials to the `postgres`
   maintenance database on the same server and runs
   `DROP DATABASE "<name>" WITH (FORCE)`. Works when the configured role owns the
   database, local or remote.
2. If that is refused for lack of privilege and the server is on this host (the URL's
   host is `localhost`, a loopback address or a socket path) and a `postgres` OS user
   exists: run the same statement through `runuser -u postgres -- psql`.
3. If neither can drop it but the database is reachable: `papyrus db wipe --yes`
   empties it, and the summary states plainly that the data is gone but the empty
   database `<name>` still exists and needs a superuser to drop.

If the database cannot be reached at all, the script stops at step 2 with everything
intact. `--skip-database` lets the user go ahead and delete the local files anyway;
the summary then says the database was **not** touched and still holds data.

The database name is taken from the config, validated as an identifier and quoted;
it is never interpolated unquoted into SQL or a shell command. The script refuses to
drop `postgres`, `template0` or `template1`.

**Other flags:** `--yes`, `--skip-database` (only valid with `--delete-data`),
`--help`. An unknown flag is an error. There is no flag that deletes data without
`--delete-data` being spelled out.

**What it never does:** drop the PostgreSQL role, uninstall PostgreSQL, drop any
database other than the one in `database_url`, or touch any path outside the ones
listed.

**New CLI commands**, in `src/database/db` with the CLI wiring in the binary crate.
Both refuse to run without `--yes` and refuse while the service is running:

- `papyrus db drop --yes`: as described in step 1. Exit codes distinguish "dropped",
  "permission denied" and "unreachable" so the script can choose the next step.
- `papyrus db wipe --yes`: drops every object Papyrus's migrations created (tables,
  types, the migrations bookkeeping table) in one transaction.

Integration tests: migrate, wipe, confirm the schema is empty, migrate again cleanly;
create a scratch database, migrate, drop, confirm it no longer exists; drop as a role
that does not own the database returns the permission-denied code and changes nothing.

**Wiring:**

- Add `uninstall.sh` to the assets in `ci/package.sh`/`release.yml`, to shellcheck in
  `just check`, and to the header check.
- Extend `ci/install-test.sh`, in every container of the matrix:
  - install, then default uninstall: binary and unit are gone; `config.toml`,
    `master.key` and the marker file in `/var/lib/papyrus` remain; a reinstall keeps
    the same `master.key`.
  - install with a PostgreSQL server in the container and a migrated database, then
    `--delete-data --yes`: the package, `/etc/papyrus`, `/var/lib/papyrus`, the
    `papyrus` user and the database are all gone.
  - the same with the configured role not owning the database: the local-superuser
    path drops it.
  - `--delete-data --yes` with the database unreachable exits non-zero and removes
    nothing; adding `--skip-database` removes the local files and reports the
    database as untouched.
  - `--delete-data` with no terminal and no `--yes` exits non-zero and removes nothing.
  - uninstall when nothing is installed exits 0.
- Add the uninstall section to `docs/releasing.md` or a short `docs/INSTALL.md`.

## 8. README

Replace the root `README.md` with exactly this structure and wording (fix the
repository slug if `origin` differs): a `# Papyrus` title, a description, Install,
Uninstall, License. Nothing else: no badges, screenshots, feature tables, contributing
or development sections.

````markdown
# Papyrus

Centralized IT documentation.

Papyrus is a self-hosted documentation platform for managed service providers and
internal IT teams. It keeps everything you need to know about the environments you
support in one place: the organizations you look after, their sites and contacts,
devices and other assets, credentials, and written procedures, all linked to each
other so the answer to "what is this, who owns it and how do I get in" is one search
away.

It runs on your own server as a single service backed by PostgreSQL, and installs from
a native package on Debian, Ubuntu, RHEL, AlmaLinux and Rocky Linux (x86_64).

Papyrus is in early development. Not everything described above is built yet.

## Install

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo bash
```

Run the same command again at any time to update to the latest release. Your
configuration and data are kept.

## Uninstall

Remove Papyrus and keep its configuration and data:

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash
```

Remove Papyrus and delete its configuration, encryption key and database. This cannot
be undone:

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash -s -- --delete-data
```

## License

Copyright (C) 2026 Quartz Systems. Papyrus is released under the
[MIT license](LICENSE).
````

## 9. Tests

- Component tests (Vitest + Testing Library), with the API client mocked:
  - Header shows the Admin tab for an admin and not for a member.
  - Header shows the first and last name joined, and the active tab for the current route.
  - Login: validation errors, the 401 message, password cleared after failure,
    navigation on success, `redirect` honored only when it is a safe path.
  - Route guard: signed-out access to `/dashboard` goes to `/login?redirect=/dashboard`;
    a member at `/admin` sees the not-authorized page.
- API tests: `me` returns `first_name`, `last_name` and `role`; `/api/v1/admin/ping` is 204 for an
  admin, 403 for a member, 401 without a session.
- `just check` runs the Vitest suite. CI needs no new jobs.

## 10. Order of work and commit points

1. `first_name`/`last_name` migration, model, `admin create` flags, `me` response,
   API tests
2. `/api/v1/admin/ping` with authz and tests; regenerate `schema.d.ts`
3. Mantine, router and query setup; theme; test tooling wired into `just check`
4. Session query, permission helper, route guards, 401 handling
5. Login page
6. App frame, header, tabs, user menu, sign out
7. Placeholder pages, not-found and not-authorized pages, document titles
8. Component tests
9. `papyrus db drop` and `papyrus db wipe` with their integration tests
10. `uninstall.sh`, release asset wiring, extended install test
11. `README.md`; `CHANGELOG.md` entry under `Unreleased`

## 11. Acceptance

- `just check` passes; `ci.yml` is green on the pushed branch.
- `just build` still yields one static binary and the UI works when served from it,
  including a hard refresh on `/organizations`.
- Signed out, every app path leads to the login page. After signing in from
  `/login?redirect=/organizations` the user lands on Organizations.
- An admin sees three tabs; a member sees two, and visiting `/admin` directly shows
  the not-authorized page while `/api/v1/admin/ping` returns 403.
- The header shows the person icon and the first and last name given to
  `papyrus admin create`.
- Sign out returns to the login page, and the browser's Back button does not reveal
  the app.
- No request leaves the origin: no fonts, scripts or styles from other hosts.
- At 360px wide the header fits on one line.
- `ci/install-test.sh` passes in all four containers including the uninstall cases:
  default uninstall keeps config, key, state and database; `--delete-data --yes`
  leaves nothing, the database included; an unreachable database stops it with
  nothing removed; without a terminal and without `--yes` it refuses.
- A `dry_run` dispatch of `release.yml` lists `uninstall.sh` among the assets.
- `README.md` matches section 8.
- `VERSION` is unchanged and no release was cut.

## 12. Out of scope

Organization list and detail, dashboard content, admin screens, user management,
password reset, TOTP, SSO, a light theme or theme toggle, a logo, notifications,
global search, internationalization, browser end-to-end tests.

## 13. Assumptions (flag if wrong)

| Decision | Value |
|---|---|
| Color scheme | Dark only, Mantine default theme, no custom palette yet |
| Brand | Text wordmark "Papyrus" |
| Sign out | In a menu under the user's name |
| Uninstall default | Keeps config, key, state and database |
| `--delete-data` | Drops the database and deletes config, key, state and user; the PostgreSQL role and server are left |
| Admin tab rule | `role == admin`, behind a single `can()` helper |
| Name | `first_name` and `last_name` columns; full name is derived, never stored |
| Repository | `quartzsystems/papyrus` in README URLs (take the real slug from `origin`) |
