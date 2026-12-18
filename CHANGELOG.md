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
