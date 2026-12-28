# Decisions

The specification left some points open. This document records what was chosen,
why, and where the choice shows up. A decision that belongs to the user is
listed at the end and is *not* taken here.

## Format

1. **Fixtures reuse the format testium already reads** — `rule`, `positive` and
   `negative`, each case with `name`, `language` and `code`. An optional `path`
   was added to select the grammar variant of TypeScript (`.tsx`). Reason: a
   migration of our own catalogue needs no rewrite, and a consumer that already
   reads testium fixtures reads these.
2. **A fixture has to parse.** A snippet the grammar rejects fails the run
   instead of being reported as a non-match. Reason: a broken fixture hides a
   broken rule.
3. **`precision` is required and may be empty.** The format says the precision
   programme fills it; the seed rules carry `precision: ""`. Whether a rule is
   *precise enough* is a review judgement, not a machine check.
4. **Security rules carry a CWE tag** — `rule.security_cwe` fails a
   `quality: security` rule without one. An OWASP tag is expected when one
   applies, but that cannot be checked mechanically.
5. **Out-of-scope topics are review criteria**, not pipeline checks: dependency
   vulnerabilities, formatter-only style and anything needing type inference or
   cross-file dataflow. Reason: a machine check would either be fuzzy or reject
   good rules; the reviewer is the right place for it.
6. **`original: true` means "written originally", not "written here".** The
   seed rules were written for testium and migrated, so they declare
   `original: true` with a `source` that points at testium. A rule derived
   from a third-party source declares `original: false`, its `source_licence`
   and what changed.
7. **`standards` travels in the rule and in the manifest.** A rule may declare
   `standards` with `cwe`, `owasp-2021` and `owasp-2025`; the schema checks the
   shape and the validator demands the block of a security rule — one whose
   `quality` is `security` or that carries the `security` tag — with at least
   one CWE identifier and one OWASP Top 10 category of either edition.
   `manifest.json` repeats the block per rule, next to `precision`. Reason: the
   mapping is knowledge a consumer needs to group findings by a standard, and
   testium already declares it, so the sync copies it instead of dropping it.
   The pack asks for a category of either edition while testium asks for both,
   so a rule that has to load in testium still declares both; the sync copies
   what testium declares. The rule schema is `1.2.0` and
   `target_schema_version` moves with it: a pack whose rules carry a field the
   published `1.0.0` schema does not accept cannot claim that schema.
   Schema `1.2.0` also adds the optional manifest `signature` block (see
   [`FORMAT.md`](FORMAT.md)): the builder emits it when
   `keys/testium-db.pub` exists in the repository root, and the schema
   requires its five fields and rejects unknown keys when it is present.

## Tools

1. **Rust workspace under `tools/`**, as the proposed layout asks:
   `tools/tdb-core` (library) and `tools/tdb-cli` (binary `testium-db`). The
   tools use the `ast-grep` crates directly and depend on nothing of testium.
2. **All YAML goes through `ast-grep-config`**, the same parser the rule cores
   need. Reason: one parser, and a rule that parses here parses in the engine.
3. **The schemas are applied by a small evaluator in the repository** that
   implements the subset of JSON Schema 2020-12 the schemas use and refuses any
   other keyword. Reason: no extra dependency, and a keyword can never be
   silently ignored. The schema files stay standard documents any other tool
   can check.
4. **Pack metadata lives in `catalogue.json`**, not TOML, so the tools need no
   parser beyond JSON and YAML.
5. **The pack has no top-level directory** and stores entries in a fixed order
   with normalised metadata and a gzip header without date, so the same
   catalogue produces the same bytes. `testium-db-<version>.tar.gz.sha256` and
   `latest.json` are written next to it.
6. **A pack is only built from a catalogue that validates and whose fixtures
   pass.** `testium-db pack` runs the validator and the fixture runner first
   and writes nothing when either fails.
7. **`docs/RULES.md` is generated and committed**; the pipeline fails when the
   committed file does not match a fresh generation.
8. **The licence gate scans the whole rule and fixtures text** for markers of a
   rejected source, not only the declared licence. Reason: a copied rule with a
   permissive licence field is exactly the contamination the database has to
   prevent.

## Seed content

1. **The seed was migrated by a script, and the sync script is in the
   repository.** The first migration used a throwaway script, which made a
   second sync impossible to reproduce from the record alone; `tools/sync.py`
   now reads a local checkout of testium and writes the rule files, and
   [`SYNC.md`](SYNC.md) documents the procedure. It stays a maintenance tool:
   nothing in the build, the tests or the pack depends on it or on testium, and
   it reads the catalogue at the commit a ref resolves to, never at a moving
   branch. The source commit and the provenance block are recorded in
   [`SEED.md`](SEED.md).

## Compatibility note for the user

1. **testium's rule loader rejects unknown fields**, and `provenance` is a new
   field. A consumer that hands these rules to that loader as it is today will
   get a parse error; either the loader has to accept `provenance`, or the
   consumer has to strip the block before handing the rule over. This is a
   change in testium, which this project does not make.

## Product decisions

1. **The database is Apache-2.0.** `LICENSE` carries the Apache License 2.0
   text, `Cargo.toml` declares `license = "Apache-2.0"`, and the README and
   `docs/LICENSES.md` state it. Rules keep their own provenance licence; the
   seed rules are Apache-2.0 because they come from testium. The tools remain
   `publish = false` so a crate cannot be pushed to a registry by accident.
2. **Hosting is GitHub at `alfonsodg/testium-db`.** The repository is public,
   contributions arrive as pull requests, and each published pack version is a
   GitHub Release asset. The local checkout keeps `origin` pointing at that
   repository.
3. **Packs are signed with minisign, by the release workflow.** The key has
   been generated: the public key is committed at `keys/testium-db.pub`
   (fingerprint `DEC3EB8CC2763363`), and the private key lives only as the
   `MINISIGN_SECRET_KEY` GitHub Actions secret of the
   `alfonsodg/testium-db` repository — not in the repository, not on a
   maintainer machine and never in an artifact. Pushing a tag `v<version>`
   triggers `.github/workflows/release.yml`, the only provenance of a
   signature: it checks the tag against `catalogue.json`, runs the catalogue
   checks, builds the pack twice and compares the bytes, writes the secret
   to a temporary file with `install -m 600`, signs the checksum file
   (`testium-db-<version>.tar.gz.sha256` produces
   `testium-db-<version>.tar.gz.sha256.minisig`), verifies the signature
   with the committed public key, shreds/removes the temporary file, writes
   the `SIGNATURE.json` provenance next to the assets and creates the
   GitHub Release. A consumer verifies the signature with
   `keys/testium-db.pub` before checking the SHA-256 of the tarball. See
   [`RELEASES.md`](RELEASES.md).
4. **One pack may mix the allowed licences.** Splitting per licence would
   multiply versions and break the single `latest.json` pointer. The manifest
   carries `licences`, a sorted list of the unique SPDX identifiers used by
   the pack, and every rule entry carries its own `licence`; a consumer can
   filter or refuse rules it does not accept.
5. **The precision programme publishes in the rule and the manifest.** Each
   measurement is a pull request that fills the rule's `precision` field
   (empty means not measured yet). `manifest.json` repeats `precision` per
   rule, and the generated `docs/RULES.md`, carried inside the pack, renders
   it next to the rule. There is no separate precision file to drift out of
   sync.
