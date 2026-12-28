# Signing key

`testium-db.pub` is the minisign public key that verifies the detached
signatures of published packs. Its fingerprint is `DEC3EB8CC2763363`:

```bash
minisign -V -p keys/testium-db.pub -m testium-db-<version>.tar.gz.sha256
```

The matching private key lives only as the `MINISIGN_SECRET_KEY` GitHub
Actions secret of the `alfonsodg/testium-db` repository. It is not in this
repository, not on a maintainer machine and never in a release artifact.
The release workflow signs with it and removes the temporary key file
afterwards; see [`docs/RELEASES.md`](../docs/RELEASES.md).
