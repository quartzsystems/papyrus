# Changelog

All notable changes to Papyrus are recorded here. Add entries under
`Unreleased`; `ci/version.sh prepare X.Y.Z` turns that section into a release.

## Unreleased

- Project scaffold (milestone M0).
- Web UI (UI1): sign-in page, application header with Dashboard,
  Organizations and Admin tabs and a sign-out menu, placeholder pages, the
  Papyrus logo and favicon. Dark color scheme.
- Users have a first and last name; `papyrus admin create` takes
  `--first-name` and `--last-name`. The `display_name` field is gone from the
  API; existing users get the part of their e-mail address before `@` as
  first name.
- `GET /api/v1/admin/ping`: 204 for administrators, 403 for everyone else.
- `uninstall.sh`: removes Papyrus and keeps its data, or with `--delete-data`
  also drops the database and deletes the configuration, master key, state and
  system user. Published with each release and listed in `SHA256SUMS`, as is
  `install.sh`.
- `papyrus db info`, `papyrus db drop --yes` and `papyrus db wipe --yes`.
- Profile pictures: users have an optional picture (PNG, JPEG or WebP, at
  most 512 KiB) stored in the new `user_avatars` table. User records carry
  `avatar_url`, null for the default picture. `GET /api/v1/users/{id}/avatar`,
  `PUT /api/v1/me/avatar` and `DELETE /api/v1/me/avatar`.
- Web UI: Quartz green as the primary color, darker sign-in card with the
  copyright and a "Forgot password?" page, thinner header, user menu with
  picture, name and email, page titles as "Page — Papyrus".
- `install.sh` sets up PostgreSQL on a fresh install with no database
  configured: installs the distribution's server (15 or newer) if none is
  running, creates a `papyrus` role and database, writes `database_url`,
  migrates and starts the service. `PAPYRUS_DATABASE_URL=...` uses another
  database instead; `--external-database` skips the setup. Updates never touch
  PostgreSQL.
- User management: `GET`/`POST /api/v1/users` and `PATCH`/`DELETE
  /api/v1/users/{id}`, for administrators. Deleting a user archives it, ends
  its sessions and frees its e-mail address; nobody can delete themselves or
  change their own role. Users record when they last signed in
  (`last_login_at`, backfilled from the audit log) and have a random
  nine-digit `short_id` for short web addresses.
- Roles and groups. Built-in roles Administrator, Manager, Editor, Creator
  and Read-only replace `member` (existing members become Read-only), and
  administrators can define custom roles from a list of permissions
  (`GET`/`POST /api/v1/roles`, `PUT`/`DELETE /api/v1/roles/{id}`; deleting a
  role moves its users to a chosen built-in role). Users work in all
  organizations or in selected ones, plus those of their groups
  (`GET`/`POST /api/v1/groups`, `PUT`/`DELETE /api/v1/groups/{id}`); a group
  can take new organizations automatically. Organization lists and reads
  follow that access. `GET /api/v1/me` carries the user's `permissions`.
  Admin pages for Roles and Groups; the Users form sets the role, organization
  access and groups.
- Web UI: an Admin sidebar (Settings, Users, Roles, Groups, Activity Logs,
  Import Data, Export Data), a breadcrumb bar, a Users table with New User and
  Edit User pages and a delete confirmation, and 2px corners throughout.
- Organizations have a type and a status, picked from lists that start with
  Client, Prospect, Vendor, Partner and Internal, and Active and Inactive;
  anyone who can create organizations adds more (`GET`/`POST
  /api/v1/organization-types` and `/api/v1/organization-statuses`). They also
  have a description, a nine-digit `short_id`, an optional logo (`GET`/`PUT`/
  `DELETE /api/v1/organizations/{id}/logo`) and a primary location, the first
  of their locations. Each user has favorite organizations (`PUT`/`DELETE
  /api/v1/organizations/{id}/favorite`) and the ten they opened last
  (`GET /api/v1/organizations/shortcuts`); `GET /api/v1/organizations/{id}`
  takes the id or short id and counts as opening it.
- `GET /api/v1/organizations` searches (`q`), sorts (`sort`, `order`) and
  pages with `offset` and `limit`, returning `matching` and `total` counts;
  `cursor` and `next_cursor` are gone.
- Web UI: the Organizations page shows Recents, Favorites and a searchable
  list with selection, favorite stars, edit and archive; New Organization and
  Edit Organization pages, with types and statuses added as you type, the
  primary location and a logo shrunk in the browser. Every table sorts by any
  column and has resizable columns, remembered per browser. Permission names
  are in title case, and red icon buttons hover in solid red.
- Organization types and statuses can be renamed and archived by
  administrators: `PATCH /api/v1/organization-types/{id}`,
  `POST /api/v1/organization-types/{id}/archive` and the same for
  `/api/v1/organization-statuses`, each audited. An archived one is no longer
  listed or accepted for new choices; organizations that have it keep it, and
  its name can be used again. The lists now carry `organization_count`.
- Web UI: a Default Types group in the Admin sidebar, with Organization Types
  and Organization Statuses pages to add, rename and archive them.
- Web UI: organizations open from the list and from Recents and Favorites, at
  `/organizations/<short id>`: the organization's name on top, breadcrumbs
  such as Organizations / Name / Home, an overview on Home, and a sidebar with
  Home and a Primary group (Contacts, Locations, Passwords, Documents,
  Vendors / Support, Configurations; not built yet). Editing moves to
  `/organizations/<short id>/edit`. Sidebar headings collapse with the arrow on
  their right, remembered per browser.
- Two-factor authentication with an authenticator app (TOTP, RFC 6238). Users
  with it sign in with their password and then a six-digit code or one of ten
  single-use recovery codes: `POST /api/v1/auth/login` answers `202` with an
  `MfaChallenge` and a `papyrus_mfa` cookie, and `POST /api/v1/auth/mfa/verify`
  starts the session. Users without it sign in exactly as before. Wrong codes
  end the sign-in after five and lock code entry for 15 minutes after ten in a
  row. Own account: `GET /api/v1/me/mfa`, `POST /api/v1/me/mfa/totp/enroll`,
  `/confirm` and `/disable`, and `POST /api/v1/me/mfa/recovery-codes`.
  `POST /api/v1/users/{id}/mfa/reset` and `papyrus admin reset-mfa --email`
  turn it off for someone locked out. User records carry `mfa_enabled`; the
  session carries `mfa_enrollment_required`.
- Instance settings: `GET`/`PUT /api/v1/settings/security` with `require_mfa`
  and a password policy (minimum length from 8 to 128, default 12, and
  optional uppercase, lowercase, digit and symbol). With `require_mfa` on,
  users without a second factor can only set one up until they have. New
  passwords (API and `papyrus admin create`) follow the policy;
  `GET /api/v1/password-policy` lets forms show it.
- TOTP secrets are sealed with a new instance key (`instance_keys`), wrapped by
  the master key. `papyrus serve` refuses to start if the master key does not
  match the database. Keep the server's clock synchronized.
- Web UI: the sign-in card asks for the code (or a recovery code) after the
  password, and walks users the instance requires to use two-factor
  authentication through setting it up: QR code, the key under it, a code to
  confirm, then the recovery codes. Admin / Settings has a Security tab for the
  MFA requirement and the password policy. A user's edit page shows whether
  they use MFA and can reset it; the Users list shows it in the MFA column.
  The user form checks the first password against the policy.
- Organization passwords: folders, a username, URL, category and notes, and a
  value and TOTP secret sealed with the organization's own data key. The
  Passwords page lists folders and passwords with search, Include Archived and
  a count; copy the username, password or one-time code, or open the URL, from
  each row. Each password has a page at its nine-digit id with its strength,
  the value and code on request, notes and when the value last changed, and
  new and edit pages with a generator and a strength meter. Revealing a value
  or a code is audited. Migration 0016.
- Administrators can require two-factor authentication of one user, in the
  user form, without requiring it of everyone (migration 0015).
- The breadcrumb bar has its own shade, between the page's and the header's.
- Password access: everyone in the organization, specific users and groups,
  or only the creator, set in a Security panel on the password form;
  administrators always see them (migration 0017). Folders can be selected and
  deleted (their passwords move to the top level), show how many passwords
  they hold, and take passwords dragged onto them. The sidebar shows the
  organization's password count. The password form and page follow a simpler
  label-and-value layout.
- Tables fill the page however their columns are sized, keep the Actions
  column pinned at the right, and double-clicking a column's edge puts just
  that column back.
- The sidebar resizes from its edge (double-click for the default width) and
  collapses to icons, by its button or by dragging it narrow; long names end
  in an ellipsis. Page titles use em dashes throughout.
- Failed sign-ins record the e-mail address only when it is one (otherwise
  `"malformed": true`), and an e-mail over 254 bytes or a password over 1024
  bytes is refused before any lookup or hashing.
- Every response carries a Content Security Policy, HSTS, `Referrer-Policy`,
  `X-Content-Type-Options`, `X-Frame-Options` and `Permissions-Policy`, and API
  responses that set no caching of their own are `Cache-Control: no-store`.
- The session cookie is now `__Host-papyrus_session` and the sign-in challenge
  cookie `__Secure-papyrus_mfa`. **Everyone is signed out by this upgrade**:
  sessions under the old `papyrus_session` name are no longer accepted, and
  signing out clears that name too.
- `GET /api/v1/health` answers only `{"status": "ok"}`; the version and build id
  moved to `GET /api/v1/me` (`version`, `build_id`) and stay in `papyrus
  --version`. An organization you cannot access is `404 No such organization`
  on every route, by id or short id, instead of `403`, and `GET /users` and
  `GET /groups` no longer list the ids of organizations you cannot access
  (saving a user or group keeps them).
- Behind a reverse proxy the client address comes from `X-Forwarded-For`, read
  only from the proxies in the new `trusted_proxies` setting
  (`PAPYRUS_TRUSTED_PROXIES`, default `127.0.0.1` and `::1`); the rate limit,
  sessions and audit log record the real client. The sign-in limit counts each
  attempt before checking it, so simultaneous guesses no longer all get
  through, and now allows 30 attempts per address, 5 per address and account,
  and 50 per account from all addresses (it was 5 per account from anywhere,
  which let anyone lock a user out). Password hashing waits at most two seconds
  for a free core and otherwise answers `503 busy`.
- Users change their own password from the user menu (`POST /api/v1/me/password`:
  the current password, and a code with two-factor authentication on); their
  other sessions end. Administrators and user managers give someone else a
  temporary password from the user's edit page (`POST /api/v1/users/{id}/password`,
  administrators' accounts only by those who manage administrators), and
  `papyrus admin reset-password --email` does it on the server. A temporary
  password, and the one a new user is created with, must be replaced at the
  first sign-in, before anything else, and stops working after 7 days. Both
  end the user's sessions and are audited.
- Someone who manages users can give only a role whose permissions they all
  have themselves, and can change, delete, or reset the password or two-factor
  authentication of only a user whose permissions they all have. A custom role
  with just "manage users" can no longer create a manager. Managers and
  administrators are unaffected.
- Sessions end after 30 minutes without activity, as well as 12 hours after
  signing in; administrators set the idle timeout (5 to 720 minutes) in Admin /
  Settings. The user menu lists where you are signed in and signs out your other
  sessions (`GET /api/v1/me/sessions`, `DELETE /api/v1/me/sessions/{id}`).
  Revealing passwords and one-time codes is limited to 60 a minute per user;
  more is refused with `429` and audited once a minute as
  `password.reveal_throttled`.
- A stored password's notes are now encrypted like its value, and its value,
  TOTP secret and notes are each sealed with associated data of their own, so
  one cannot be swapped for another. `papyrus serve` converts existing
  passwords and notes at startup, before it listens. Names, usernames, URLs and
  categories stay unencrypted, for lists and search.
- `papyrus keys rotate-master --new-key-file`, `papyrus keys rotate-instance
  --purpose auth|organizations` and `papyrus keys rotate-organization
  --organization` replace the master key, an instance key or an organization's
  data key. They refuse to run while Papyrus is running, work in one checked
  transaction and are audited. See "Rotating keys" in `docs/INSTALL.md`.
- `papyrus serve` and `papyrus migrate` log an error at startup when the
  database is on another machine and `database_url` does not use
  `sslmode=verify-full`; they still start.
- Web UI: a shown password or one-time code hides itself after 30 seconds, and
  when the tab is hidden or the page is left. 30 seconds after copying one, the
  clipboard is emptied if it still holds it.
- Releases sign `SHA256SUMS` (`SHA256SUMS.asc`). `install.sh` carries the release
  key and refuses a release whose signature is missing or bad, or a system without
  `gpgv`; `PAPYRUS_INSECURE_SKIP_SIGNATURE=1` skips the check only together with
  `PAPYRUS_RELEASE_BASE`. See `docs/INSTALL.md` for checking a release by hand.
- The plaintext `passwords.notes` column is dropped (migration 0021). Migrating
  stops with nothing changed if any row still holds notes text there; start
  the previous build once so `papyrus serve` seals them, then migrate again.
- Password categories under Admin, Default Types: administrators add, rename
  and archive them (`/api/v1/password-categories`), and the password form
  suggests them in every organization before the organization's own. A
  category stays free text. Renaming one renames it on every password that has
  it, in every organization. The list starts empty (migration 0023 removes the
  defaults 0022 added).
- Documents page for each organization, laid out like Passwords: folders
  (create, rename, delete), drag and drop into and out of them, search,
  archive and restore, and a sidebar count. Its columns are Name, Updated,
  Updated By and Owner, plus an empty flag column for later. New offers
  Document, Folder, File Upload and Canvas; only Folder works so far.
  `/api/v1/organizations/{id}/documents`, `/api/v1/documents/{id}` and
  `/api/v1/document-folders/{id}`; organization details carry
  `document_count`. Renaming a document records who changed it and when;
  moving or archiving it does not.
- Folders inside folders, for passwords and documents: drag a folder onto
  another (not into itself or one inside it), or onto the page heading for the
  top level; New Folder adds one inside the folder being shown; the breadcrumb
  bar names the whole path. Deleting a folder moves what it holds up one
  level. Folder names are unique among siblings. Folders carry `parent_id`;
  `PATCH /api/v1/password-folders/{id}` and `/document-folders/{id}` rename
  and move (migration 0027).
- Document statuses under Admin, Default Types: a name and a dot color from
  the theme's palette each, shown in the Documents flag column, which sorts by
  them. Defaults: Draft, Unverified, Needs Revision and Complete
  (`/api/v1/document-statuses`). Documents carry `status`; changing it counts
  as a change to the document.
- Canvases: New, Canvas on the Documents page makes "Untitled Canvas" in the
  folder being shown and opens it. A canvas fills the page with a dot grid and
  no scrollbars: scroll moves it up and down, Shift+scroll sideways,
  Ctrl+scroll (or a pinch) zooms around the pointer, and dragging with the
  middle or right button moves it. Its title, top left, renames it when
  clicked. Documents carry `kind`, `document` or `canvas` (migration 0028).
- A canvas shows the folders it is in in the breadcrumbs, opens where it was
  left in that browser, and has Edit (the title renames while editing) and
  Archive top right; an archived canvas offers Restore. Its grid dots are
  darker and sit on whole pixels.
- Dragging with the left button on a canvas draws a see-through selection box
  in the Quartz green, and moves the canvas when dragged to an edge; there is
  nothing on a canvas to select yet.
- The password sidebar opens 420 pixels wide.
- File Upload on the Documents page opens the system's file picker for a PDF
  or text file, which joins the list in the folder being shown, named after
  the file. Its page shows it: a PDF's pages drawn by pdf.js (its legacy
  build, for browsers without the newest JavaScript), bundled and served by
  Papyrus itself, and a text file as written, at its own size. It downloads
  from the page and archives like any other document. Contents are sealed on disk with the attachments; PDFs may be up
  to 512 MiB and text files 16 MiB. Uploading and opening one are audited
  (migration 0029).
- A password's page and its edit page show the folders it is in in the
  breadcrumbs.
- Reading a stored file no longer makes the server panic once the whole file
  is sent, which left attachment downloads and file documents unfinished.
- Folders have nine-digit ids, as passwords and documents do, and a folder's
  address uses it: `?folder=123456789` (migration 0030).
- Uploaded files have no Edit, on their page or in the table: they are shown
  as they are.
- Create Password has the same sidebar as a password's page: Security there,
  and Attachments, Related Items and Revisions once it is saved.
- Buttons hover alike: neutral ones light up gray, and Delete and Archive fill
  with the red of the tables' Delete.
