# Changelog

All notable changes to the packs of this database are recorded here. The
version of a pack is the `version` of `catalogue.json`; a published version is
immutable.

## Unreleased

## 0.2.1

- Signed packs and provenance: the public key is committed at
  `keys/testium-db.pub` (minisign fingerprint `DEC3EB8CC2763363`), and the
  tag-triggered GitHub Actions release workflow signs the checksum file,
  verifies the signature, publishes `SIGNATURE.json` provenance next to the
  assets and creates the GitHub Release. The private key lives only as the
  repository secret `MINISIGN_SECRET_KEY`.
- Rule and manifest format `1.2.0`: a manifest may carry an optional
  `signature` block with `algorithm`, `key_fingerprint`, `public_key`,
  `signed_file` and `signature_file`; the builder emits it when the public
  key exists in the repository root, and the schema requires all five
  fields and rejects unknown keys when it is present. No rule content
  changes in this version.

## 0.2.0

- Synced the 90 seed rules with the testium catalogue at commit
  `c799f98216fe6d5a8f517c95e26561fe09e72d90`: `precision` (60 rules are
  measured now), `status` (30 rules are `beta`) and the new `standards` block
  (44 security rules) come from that commit, and every `provenance.source`
  points at it. The procedure is `docs/SYNC.md`, implemented by
  `tools/sync.py`.
- Rule and manifest format `1.1.0`: a rule may declare `standards` with `cwe`,
  `owasp-2021` and `owasp-2025`, and a security rule has to declare at least
  one CWE identifier and one OWASP Top 10 category of either edition. The
  manifest repeats `standards` per rule, next to `precision`.
- Tools: the validator checks the `standards` block of a security rule
  (`rule.standards_missing`, `rule.standards_cwe`, `rule.standards_owasp`).

## 0.1.0

- First pack: 90 rules migrated from the testium catalogue — 30 Rust, 30
  Python, 15 TypeScript and 15 JavaScript — each with its fixtures and a
  provenance block pointing at the testium commit it comes from. See
  `docs/SEED.md`.
- Tools: validator, fixture runner, licence gate, pack builder and
  documentation generator (`tools/`), with the rule, fixtures and manifest
  schemas (`schema/`) and the rejected-source markers (`policy/`).
- Licence: the database is Apache-2.0 (`LICENSE`, workspace metadata).
- Hosting and releases: public GitHub repository; packs published as GitHub
  Release assets with minisign detached signatures of the checksum file.
- Manifest: adds the sorted `licences` summary and the per-rule `precision`
  field, and documents mixed licences and precision publication.
