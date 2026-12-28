# Rule and pack formats

This document describes the two formats the database publishes: the rule
format, read by any tool that wants to consume the knowledge, and the pack
format, the downloadable unit. Both are deliberately boring: YAML, JSON and a
tarball.

The machine readable definitions live in [`schema/`](../schema):

| File | Defines |
| --- | --- |
| `schema/rule.schema.json` | one rule file |
| `schema/fixtures.schema.json` | one fixtures file |
| `schema/manifest.schema.json` | the manifest of a pack |

They are JSON Schema 2020-12 documents. The validator applies them with a small
evaluator that implements the subset of keywords they use and **refuses** a
schema that uses any other keyword, so nothing can be silently ignored. The
supported keywords are listed in `tools/tdb-core/src/schema.rs`.

How the rules are kept in step with the catalogue of testium is described in
[`docs/SYNC.md`](SYNC.md).

## Rule file

Path: `rules/<language>/<id>.yml`. `<language>` is one of `rust`, `python`,
`javascript`, `typescript` and has to be one of the languages the rule
declares. Unknown fields are rejected.

```yaml
id: rust-no-unwrap            # stable identifier, lowercase, also the file name
title: Avoid unwrap on a Result or an Option
message: "Handle the error instead of unwrapping."
description: "..."            # optional, longer explanation
severity: major               # blocker | critical | major | minor | info
quality: reliability          # security | reliability | maintainability | performance
languages: [rust]
tags: [cwe-755]
standards:                    # optional; required of a security rule
  cwe: [CWE-755]              # this rule declares no OWASP category
effort: 10m                   # whole number + m | h | d
status: ready                 # ready | beta | deprecated
precision: ""                 # filled by the precision programme
rule:                         # ast-grep core: atomic, relational or composite
  pattern: $EXPR.unwrap()
constraints: {}               # optional metavariable constraints
utils: {}                     # optional reusable sub-rules
transform: {}                 # optional metavariable transformations
overrides: []                 # optional per-path overrides
provenance:
  source: "https://example.org/blog/why-unwrap-is-bad"
  author: "name or handle"
  licence: MIT                # SPDX identifier of the rule itself
  original: true              # written for this database, not copied
```

### Fields

- `id` (required) — identifier matching
  `^[a-z0-9]+(?:[-._][a-z0-9]+)*$`, 3 to 64 characters. It is also the file
  name and is unique in the database.
- `title` (required) — one short line, 5 to 120 characters.
- `message` (required) — what the reader of a finding is told, 5 to 500
  characters.
- `description` (optional) — longer explanation, up to 4000 characters.
- `severity` (required) — `blocker`, `critical`, `major`, `minor` or `info`.
- `quality` (required) — `security`, `reliability`, `maintainability` or
  `performance`. It is the family of the rule.
- `languages` (required) — at least one language, no duplicates. The first one
  is the primary language: it decides the directory and the documentation
  group.
- `tags` (required) — free tags such as `cwe-755`; may be empty. A security
  rule carries at least one `cwe-<number>` tag.
- `effort` (required) — remediation effort: a whole number followed by `m`,
  `h` or `d`.
- `status` (required) — `ready`, `beta` or `deprecated`.
- `precision` (required) — measured precision of the rule; empty until the
  precision programme fills it.
- `standards` (optional, required of a security rule) — the standards the rule
  maps its findings to; see [Standards](#standards).
- `rule` (required) — the ast-grep rule core.
- `constraints`, `utils`, `transform` (optional) — the parts of an ast-grep
  rule that live next to the core.
- `overrides` (optional) — per-path overrides: `paths` (gitignore patterns),
  optional `enabled`, optional `severity`.
- `provenance` (required) — where the rule comes from and under which
  licence.

### The rule core

`rule` is an ast-grep rule: atomic (`pattern`, `kind`, `regex`), relational
(`inside`, `has`, `precedes`, `follows`) or composite (`all`, `any`, `not`,
`matches`). The schema only requires it to be a non-empty object; the real
check is stronger — the validator compiles the core for every language the
rule declares, and the fixture runner compiles it again for every case.

### Standards

`standards` maps the findings of a rule to the standards a reviewer recognises:

```yaml
standards:
  cwe: [CWE-78]          # CWE identifiers: `CWE-` and digits
  owasp-2021: [A03]      # categories of the OWASP Top 10 2021
  owasp-2025: [A05]      # categories of the OWASP Top 10 2025
```

- `cwe` — identifiers of the form `CWE-<digits>`; no duplicates.
- `owasp-2021` and `owasp-2025` — categories `A01` to `A10` of the edition;
  no duplicates. The two editions number their categories differently, so a
  rule that maps to a category declares it per edition.
- Each list may be empty, and a rule of another quality may declare the block.

A **security rule** — one whose `quality` is `security`, or that carries the
`security` tag — has to declare at least one CWE identifier and one OWASP Top 10
category of either edition. The schema checks the shape of the block; the
validator checks the requirement, with the codes `rule.standards_missing`,
`rule.standards_cwe` and `rule.standards_owasp`. testium asks for a category of
*both* editions, so a rule that has to load there declares both; the sync copies
whatever testium declares.

### Fields of the testium rule file this format does not carry

The rule file of testium accepts two fields this format does not publish, and
the sync refuses to copy a rule that declares either of them instead of
dropping the field silently:

- `fix` — the quick fix of a rule, a `title` and an ast-grep replacement
  template. It is validated against the compiled rule core by the engine that
  applies it, so it belongs to the analyser and not to the knowledge base.
- `parameters` — retired in testium, which rejects a rule that still declares
  it.

### Provenance

- `source` (required) — reference the rule comes from or is inspired by.
- `author` (required) — name or handle of the author of this text.
- `licence` (required) — SPDX identifier of the rule text; checked against the
  allowlist.
- `original` (required) — `true` when the text was written originally, for
  this database or for the project it was migrated from, and not copied from a
  rejected source.
- `source_licence` (required when `original: false`) — SPDX identifier of the
  source, which has to be in the allowlist too.
- `notes` (required when `original: false`) — what changed with respect to the
  source.

`original: true` does not mean the rule has no source: `source` still records
where it comes from, which is what makes the database auditable.

## Fixtures file

Path: `rules/<language>/<id>.fixtures.yml`.

```yaml
rule: rust-no-unwrap
positive:
  - name: unwrap on a result
    language: rust
    code: |
      fn read() -> Result<u8, ()> {
          let value = load().unwrap();
          Ok(value)
      }
negative:
  - name: expect with a reason
    language: rust
    code: |
      fn read() -> Result<u8, ()> {
          let value = load().expect("configured at start-up");
          Ok(value)
      }
```

- `rule` has to be the identifier of the rule next to it.
- `positive` and `negative` need at least two cases each.
- A case has a unique `name` and its `code`. `language` defaults to the primary
  language of the rule and has to be one of the languages the rule declares.
- `path` is optional and only matters for TypeScript: a path ending in `.tsx`
  selects the TSX grammar.
- The snippet has to parse: a fixture that the grammar rejects fails the run.

The runner compiles the rule core for the grammar of the case, parses the
snippet and counts the matches. A positive case must match at least once; a
negative case must not match at all. That is what makes a rule that stops
matching — or starts matching too much — fail the suite.

## Pack

A pack is an immutable artifact:

```text
testium-db-<version>.tar.gz
├── manifest.json      # pack name, version, catalogue version, rule count,
│                      # target schema version, and per rule: id, path,
│                      # licence, provenance and sha256
├── rules/<language>/<id>.yml
├── rules/<language>/<id>.fixtures.yml
├── CHECKSUMS.txt
├── CHANGELOG.md
└── docs/RULES.md      # generated from the metadata
```

Signing is detached so the tarball bytes stay deterministic: the release
publishes `testium-db-<version>.tar.gz.sha256.minisig`, a minisign signature
of the checksum file, and the public key at `keys/testium-db.pub`. See
[`docs/RELEASES.md`](RELEASES.md).

Next to the tarball the builder writes `testium-db-<version>.tar.gz.sha256`
(`<sha256>  <file>`) and `latest.json`, the pointer to the newest version:

```json
{
  "pack": "testium-db",
  "version": "0.1.0",
  "catalogue_version": "<sha256>",
  "target_schema_version": "1.0.0",
  "file": "testium-db-0.1.0.tar.gz",
  "sha256": "<sha256>"
}
```

### Manifest

```json
{
  "pack": "testium-db",
  "version": "0.1.0",
  "catalogue_version": "<sha256>",
  "target_schema_version": "1.0.0",
  "generator": "testium-db-tools/0.1.0",
  "rule_count": 90,
  "licences": ["Apache-2.0"],
  "rules": [
    {
      "id": "python-no-bare-except",
      "path": "rules/python/python-no-bare-except.yml",
      "fixtures": "rules/python/python-no-bare-except.fixtures.yml",
      "languages": ["python"],
      "severity": "major",
      "quality": "reliability",
      "status": "ready",
      "precision": "",
      "standards": {
        "cwe": ["CWE-78"],
        "owasp-2021": ["A03"],
        "owasp-2025": ["A05"]
      },
      "licence": "Apache-2.0",
      "provenance": {
        "source": "...",
        "author": "...",
        "licence": "Apache-2.0",
        "original": true
      },
      "sha256": "<sha256 of the rule file>",
      "fixtures_sha256": "<sha256 of the fixtures file>"
    }
  ]
}
```

Rules are sorted by identifier. `licences` is the sorted list of the unique
rule licences in the pack; `precision` is the measured precision published by
the precision programme (empty until measured), and `standards` is the mapping
of the rule, present only when the rule declares it. The manifest is validated
against `schema/manifest.schema.json` before it is written.

### Signature block (schema 1.2.0)

Since schema `1.2.0` — the `$id` of both `schema/rule.schema.json` and
`schema/manifest.schema.json`, and the `target_schema_version` of pack
`0.2.1` — a manifest may carry an optional root `signature` block naming
the detached signature of the checksum file:

```json
"signature": {
  "algorithm": "minisign",
  "key_fingerprint": "DEC3EB8CC2763363",
  "public_key": "RWRjM3bCjOvD3jQXFzGj6aV5jbL2tr283/6W8ylD5D7QgNW6BoM+sVvF",
  "signed_file": "testium-db-0.2.1.tar.gz.sha256",
  "signature_file": "testium-db-0.2.1.tar.gz.sha256.minisig"
}
```

- When `signature` is present, the schema requires all five fields as
  strings and rejects unknown keys inside the block.
- The pack builder emits the block when `keys/testium-db.pub` exists in the
  repository root: the fingerprint comes from the comment line
  (`untrusted comment: minisign public key <FINGERPRINT>`), the public key
  from the second line, `signed_file` is `<pack file>.sha256` and
  `signature_file` is `<signed_file>.minisig`. When the public key file is
  absent, the block is omitted, as it was before schema `1.2.0`.
- The block is static — it carries no timestamp — so a signed pack is still
  deterministic. When the pack was signed is recorded only in the
  `SIGNATURE.json` release provenance, next to the published assets; see
  [`docs/RELEASES.md`](RELEASES.md).

### Catalogue version

The catalogue version is the SHA-256 of a text built from every rule file,
sorted by path:

```text
<path of the rule>\n<sha256 of the rule file>\n<sha256 of the fixtures file>\n
```

with `-` instead of the fixtures hash when the fixtures file is missing. A
consumer puts this value in its analysis cache key, so changing the pack
invalidates cached analyses. It can be recomputed from the pack itself.

### Determinism

The same catalogue produces the same bytes:

- entries are stored in a fixed order — manifest, rules sorted by path,
  changelog, documentation, checksums — with no directory entry;
- tar metadata is normalised: mode `0644`, owner `0:0`, empty user and group
  names, modification time `0`;
- the gzip header carries no modification time and no file name;
- no timestamp, host name or absolute path is written anywhere in the pack.

### CHECKSUMS.txt

One line per file of the pack except `CHECKSUMS.txt` itself, sorted by path,
in the format `sha256sum` writes:

```text
<sha256>  <path inside the pack>
```

## Consumer contract

- Download a pack by version, verify its checksum — and its signature when
  there is one — and install it **outside** the analysed repository.
- Treat the catalogue version as part of the analysis cache key.
- Support pinning a version for offline use; a missing or unverifiable pack is
  an error, never a silent fallback.
- A consumer that reads rules with a strict loader has to accept the
  `provenance` block; see the compatibility note in
  [`docs/DECISIONS.md`](DECISIONS.md).
