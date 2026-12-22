# Releases and signing

The version of a pack is the `version` in `catalogue.json`. A published
version is immutable: a change to any rule or fixture requires a new version,
a `CHANGELOG.md` entry and a new release. `docs/DECISIONS.md` records why the
project publishes on GitHub and signs with minisign.

## Cutting a release

1. Validate on a clean checkout with the same commands the CI runs:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo run --quiet -p tdb-cli -- validate
   cargo run --quiet -p tdb-cli -- licence
   cargo run --quiet -p tdb-cli -- fixtures
   cargo run --quiet -p tdb-cli -- docs
   git diff --exit-code docs/RULES.md
   cargo run --quiet -p tdb-cli -- pack --out packs
   ```

2. Confirm `CHANGELOG.md` has the entry for the new version and that the
   working tree is clean.
3. Create the tag `v<version>` and push it.
4. Attach to the GitHub Release:
   - `testium-db-<version>.tar.gz`
   - `testium-db-<version>.tar.gz.sha256`
   - `testium-db-<version>.tar.gz.sha256.minisig`
   - `latest.json`
5. Mark the release unsigned only when the signing key has not been
   provisioned yet; never publish a different signature for an existing
   version.

## Signing a pack

The private key is held offline by the maintainer; it is never committed,
never stored in CI variables and never attached to a release. The public key
is committed at `keys/testium-db.pub` once the key is provisioned.

```bash
minisign -G -p keys/testium-db.pub -s ~/.minisign/testium-db.key
minisign -S -s ~/.minisign/testium-db.key \
  -m packs/testium-db-<version>.tar.gz.sha256
minisign -V -p keys/testium-db.pub \
  -m packs/testium-db-<version>.tar.gz.sha256
```

The signature file is `packs/testium-db-<version>.tar.gz.sha256.minisig`.
A consumer verifies the signature first, then checks the SHA-256 line of the
checksum file against the tarball.

## Consumer verification

```bash
minisign -V -p keys/testium-db.pub \
  -m testium-db-<version>.tar.gz.sha256
sha256sum -c testium-db-<version>.tar.gz.sha256
```
