# Releases and signing

The version of a pack is the `version` in `catalogue.json`. A published
version is immutable: a change to any rule or fixture requires a new version,
a `CHANGELOG.md` entry and a new release. `docs/DECISIONS.md` records why the
project publishes on GitHub and signs with minisign.

## Cutting a release

Pushing a tag `v<version>` triggers the release workflow in
`.github/workflows/release.yml`; there is no manual assembly of a release.
The workflow fails before publishing anything when the tag is not exactly
`v$(jq -r .version catalogue.json)`.

The workflow, in order:

1. Checks out the tagged commit and installs Rust `1.100.1` (with `rustfmt`
   and `clippy`) and `minisign`.
2. Runs the catalogue checks: formatting, `clippy -D warnings`, the test
   suite, `validate`, the licence gate, the fixtures, the generated
   documentation and `git diff --exit-code docs/RULES.md`.
3. Builds the pack twice (`packs` and `packs-again`) and compares the two
   tarballs byte for byte, so a release is only published from a
   deterministic build.
4. Signs the checksum file, verifies the signature and removes the key file
   (see below).
5. Writes `SIGNATURE.json` next to the assets with the signing provenance.
6. Creates the GitHub Release for the tag with the tarball,
   `testium-db-<version>.tar.gz.sha256`,
   `testium-db-<version>.tar.gz.sha256.minisig`, `latest.json` and
   `SIGNATURE.json`. The release notes are the `CHANGELOG.md` section of the
   version, or a short generated note when that section is missing.

Before tagging, confirm `CHANGELOG.md` has the entry for the new version and
that the working tree is clean. Never publish a different signature for an
existing version.

## Where the signature comes from

The signature is produced by the GitHub Actions release workflow, on the
tagged commit. The private key lives only as the `MINISIGN_SECRET_KEY`
secret of the `alfonsodg/testium-db` repository: it is not in this
repository, not on a maintainer machine and never in a release artifact.
The workflow writes the secret to a temporary file with `install -m 600`,
signs with it, verifies the result against the committed public key, and
then shreds/removes the temporary file. Secret material is never echoed.

The public key is committed at `keys/testium-db.pub`. Its fingerprint is
`DEC3EB8CC2763363`:

```bash
minisign -S -s "$KEY" -m packs/testium-db-<version>.tar.gz.sha256
minisign -V -p keys/testium-db.pub -m packs/testium-db-<version>.tar.gz.sha256
```

`SIGNATURE.json`, published next to the assets, records the algorithm, the
key fingerprint and public key parsed from `keys/testium-db.pub`, the signed
and signature files, the signer (`testium-db maintainers`), when it was
signed (`signed_at`, UTC), the source (the GitHub Actions release workflow
reference) and the tool (`minisign` and its version). The manifest of the
pack carries the same signature block inside the tarball; see
[`docs/FORMAT.md`](FORMAT.md).

## Consumer verification

```bash
minisign -V -p keys/testium-db.pub \
  -m testium-db-<version>.tar.gz.sha256
sha256sum -c testium-db-<version>.tar.gz.sha256
```

A consumer verifies the signature first, then checks the SHA-256 line of
the checksum file against the tarball.
