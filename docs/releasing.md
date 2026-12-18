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
3. **publish** (the only job with `contents: write`) checks `SHA256SUMS`, signs it
   (see [Signing](#signing)), then
   creates the release through the API. The API also creates the lightweight tag
   `vX.Y.Z` on the commit that was built. Notes come from `ci/version.sh notes`. The
   assets are the `.deb`, the `.rpm`, `install.sh`, `uninstall.sh`, `SHA256SUMS`
   (which covers the other four) and its signature `SHA256SUMS.asc`. The release is marked latest, so
   `releases/latest/download/install.sh` and `uninstall.sh` serve it. See
   `docs/INSTALL.md` for what the two scripts do.

CI makes no commits and uses no personal identity. A `concurrency` group keeps two
release runs from racing.

## Dry run

Actions → Release → Run workflow, with `dry_run` checked (the default), or:

```
gh workflow run release.yml -f dry_run=true
```

A dry run builds and tests every asset whatever the gate says, signs `SHA256SUMS` to
prove the signing secrets work, and never publishes. The gate logs whether a real
run would publish. The packages can be downloaded from the run's `packages` artifact.

## Signing

`SHA256SUMS` is signed with an OpenPGP key whose public half is committed as
`src/packaging/release-signing-key.asc` (fingerprint
`18639B2CB3605C01A3F265AEAED8F8B71DE803B3`) and carried inline by `install.sh` and
`uninstall.sh`; `ci/package.sh` fails if an inline copy differs from the file.
`install.sh` refuses a release whose `SHA256SUMS.asc` is missing or not by that key.

The private key and its passphrase are the repository secrets `RELEASE_SIGNING_KEY`
(the ASCII-armored secret key) and `RELEASE_SIGNING_PASSPHRASE`. Only the publish
job's signing step sees them. It imports the key into a temporary keyring, signs
with the key whose fingerprint the committed public key has, deletes the keyring,
and checks the signature with `gpgv` against the committed public key. The offline
backup of the key also holds its revocation certificate.

`ci/install-test.sh` cannot use the release key: it signs its packages with a
throwaway key and runs a copy of `install.sh` that carries that key, and runs the
other cases with `PAPYRUS_INSECURE_SKIP_SIGNATURE=1`, which `install.sh` accepts only
together with `PAPYRUS_RELEASE_BASE`.

### Replacing the key

Installed systems hold no key; each run of `install.sh` trusts the key in that
script. Replace the key only if it is lost or exposed:

1. Make a new signing-only key, with no expiry, on a trusted machine:
   `gpg --quick-gen-key "Papyrus releases (Quartz Systems)" ed25519 sign never`.
   Keep the revocation certificate gpg writes to `openpgp-revocs.d/`.
2. Export the public key armored into `src/packaging/release-signing-key.asc` and
   paste the same block into `install.sh` and `uninstall.sh` (`release_key`). Update
   the fingerprint here and in `docs/INSTALL.md`.
3. Set `RELEASE_SIGNING_KEY` (`gpg --armor --export-secret-keys FINGERPRINT`) and
   `RELEASE_SIGNING_PASSPHRASE` to the new key, then run a dry run.
4. Release, saying in the notes that the key changed and giving the new
   fingerprint. If the old key was exposed, publish its revocation certificate.

Copies of `install.sh` from older releases keep trusting the old key; an exposed old
key is a reason to tell users to fetch `install.sh` again.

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
