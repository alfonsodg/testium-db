# Signing key

`testium-db.pub` is the minisign public key that verifies the detached
signatures of published packs:

```bash
minisign -V -p keys/testium-db.pub -m testium-db-<version>.tar.gz.sha256
```

The private key is held offline by the maintainer and never enters this
repository, a CI variable or a release artifact. The key has not been
provisioned yet; see [`docs/RELEASES.md`](../docs/RELEASES.md). Until the
public key is committed here, releases are marked unsigned.
