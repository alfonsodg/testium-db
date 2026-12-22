# Changelog

All notable changes to the packs of this database are recorded here. The
version of a pack is the `version` of `catalogue.json`; a published version is
immutable.

## Unreleased

- Licence: the database is Apache-2.0 (`LICENSE`, workspace metadata).
- Hosting and releases: public GitHub repository; packs published as GitHub
  Release assets with minisign detached signatures of the checksum file.
- Manifest: adds the sorted `licences` summary and the per-rule `precision`
  field, and documents mixed licences and precision publication.

## 0.1.0

- First pack: 90 rules migrated from the testium catalogue — 30 Rust, 30
  Python, 15 TypeScript and 15 JavaScript — each with its fixtures and a
  provenance block pointing at the testium commit it comes from. See
  `docs/SEED.md`.
- Tools: validator, fixture runner, licence gate, pack builder and
  documentation generator (`tools/`), with the rule, fixtures and manifest
  schemas (`schema/`) and the rejected-source markers (`policy/`).
