# Releasing

A release is the git tag `v<VERSION>` and the GitHub release that carries its
packages. CI creates both; nobody tags by hand.

## Cutting a release

1. Make sure `CHANGELOG.md` has entries under `## Unreleased`.
2. Run `ci/version.sh prepare X.Y.Z`. It writes `VERSION` and adds a
   `## X.Y.Z - <today>` heading under `## Unreleased`, so the entries move into the
   new section and `Unreleased` starts empty again.
3. Review the diff, run `just check`, commit (`Release X.Y.Z`) and push to `main`.

That is all. On that push `release.yml`:

1. **gate** reads `VERSION`. If tag `vX.Y.Z` already exists, or `CHANGELOG.md` has no
   non-empty `## X.Y.Z` section, it stops there and the run is green. This is what
   happens on every ordinary push.
2. **ci** runs `ci.yml` as a reusable workflow: `just check`, the static musl build,
   `ci/package.sh`, and the install, update and uninstall test on Debian 12,
   Ubuntu 24.04 and AlmaLinux 8 and 9.
3. **publish** (the only job with `contents: write`) checks `SHA256SUMS`, then
   creates the release through the API. The API also creates the lightweight tag
   `vX.Y.Z` on the commit that was built. Notes come from `ci/version.sh notes`. The
   assets are the `.deb`, the `.rpm`, `install.sh`, `uninstall.sh` and `SHA256SUMS`
   (which covers the other four). The release is marked latest, so
   `releases/latest/download/install.sh` and `uninstall.sh` serve it. See
   `docs/INSTALL.md` for what the two scripts do.

CI makes no commits and uses no personal identity. A `concurrency` group keeps two
release runs from racing.

## Dry run

Actions → Release → Run workflow, with `dry_run` checked (the default), or:

```
gh workflow run release.yml -f dry_run=true
```

A dry run builds and tests every asset whatever the gate says, and never publishes.
The gate logs whether a real run would publish. The packages can be downloaded from
the run's `packages` artifact.

## If something fails

- **Nothing published, run red.** Fix the problem on `main` and push. The gate sees
  that the version is still untagged and tries again.
- **Bad release published.** Do not delete or move the tag. Cut the next patch
  version with the fix. Tags are never rewritten.

## Versions

`VERSION` is the only place the product version is written. The crates stay at
`0.1.0` and `src/web/app/package.json` at `0.0.0`; the binary, `papyrus --version`,
the OpenAPI document and the packages all take the version from `VERSION` at build
time.
