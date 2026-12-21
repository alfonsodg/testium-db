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

1. **The seed was migrated by a throwaway script, not by hand, and the script
   is not in the repository.** Reason: it needs a local checkout of testium,
   and nothing here may depend on testium. The source commit and the
   provenance block are recorded in [`SEED.md`](SEED.md), which makes the
   migration reproducible by hand.

## Compatibility note for the user

1. **testium's rule loader rejects unknown fields**, and `provenance` is a new
   field. A consumer that hands these rules to that loader as it is today will
   get a parse error; either the loader has to accept `provenance`, or the
   consumer has to strip the block before handing the rule over. This is a
   change in testium, which this project does not make.

## Still open for the user

- Licence of the database itself (proposed: Apache-2.0). Until it is decided
  there is no `LICENSE` file and nothing is published to a registry.
- Hosting: GitHub and which organisation. The repository is local only; no
  remote was created and nothing was pushed.
- Signing: whether packs are signed, with which key and tooling. The pack
  format reserves the place (`SIGNATURE`) but the builder writes none.
- Whether a pack may mix licences or packs are split per licence. Today a pack
  mixes them and the manifest records the licence of every rule.
- How the precision programme publishes its data next to the rules.
