# testium-db

> **Resumen (ES):** base de conocimiento abierta de *qué* hay que evaluar en el
> código: reglas de calidad y seguridad con sus metadatos, su procedencia, su
> licencia y sus casos de prueba, publicadas en paquetes versionados y fáciles
> de descargar, para que testium (o cualquier herramienta compatible) pueda
> actualizarse igual que un antivirus actualiza sus definiciones.
>
> Este documento describe **las características generales** del proyecto. La
> implementación (validador, constructor de paquetes, documentación generada y
> CI) está en `tools/`, `schema/`, `docs/` y `.github/workflows/`; el estado
> actual está en la sección *Status*.

Open-source knowledge base of what to evaluate in code: rules for bugs,
vulnerabilities and code smells, each one with metadata, provenance, licence
and fixtures, published as versioned, downloadable packs.

`testium-db` is **not** an analyser. It stores and publishes knowledge; the
engine that evaluates it lives in testium.

## Why

- A rule set that only grows when the analyser itself is released is too slow.
- Public, permissively licensed knowledge exists (CodeQL queries and libraries
  are MIT, Bandit and gosec are Apache-2.0, Ruff and the ESLint core rules are
  MIT, Clippy is MIT/Apache-2.0), but it is written for other engines, so it
  needs a place where the testium version can be contributed, reviewed and
  published.
- Provenance and licences must be explicit and machine-checkable, otherwise a
  single copied rule can contaminate the whole database.

## What a rule is

One YAML file per rule, in the schema testium already reads from
`.testium/rules/`:

```yaml
id: rust-no-unwrap            # stable identifier, lowercase
title: Avoid unwrap on a Result or an Option
message: "Handle the error instead of unwrapping."
severity: major               # blocker | critical | major | minor | info
quality: reliability          # security | reliability | maintainability | performance
languages: [rust]
tags: [cwe-755]
effort: 10m                   # whole number + m | h | d
status: ready                 # ready | beta | deprecated
precision: ""                 # filled by the precision programme
rule:                         # ast-grep core: atomic, relational or composite
  pattern: $EXPR.unwrap()
constraints: {}               # optional metavariable constraints
overrides: []                 # optional per-path overrides
provenance:                   # what makes this database auditable
  source: "https://example.org/blog/why-unwrap-is-bad"
  author: "name or handle"
  licence: MIT                # SPDX identifier of the rule itself
  original: true              # written for this database, not copied
```

Every rule is accompanied by `<id>.fixtures.yml` with **at least two positive
and two negative cases**, so a rule that stops matching, or starts matching too
much, fails the suite.

## Pack format (the downloadable unit)

A pack is an immutable, versioned artifact:

```text
testium-db-<version>.tar.gz
├── manifest.json      # pack name, version, catalogue version (hash), rule
│                      # count, target schema version, and per rule: id,
│                      # licence, provenance and sha256 of the file
├── rules/<language>/<id>.yml
├── rules/<language>/<id>.fixtures.yml
├── CHECKSUMS.txt
├── SIGNATURE          # optional, see open decisions
├── CHANGELOG.md
└── docs/RULES.md      # generated from the metadata
```

- Versions are immutable and follow semantic versioning; a `latest` pointer is
  published next to them.
- The catalogue version is a hash of every rule and its content, so a consumer
  knows exactly which knowledge produced an analysis and can invalidate its
  cache when the pack changes.
- The format is deliberately boring (a tarball plus JSON) so that any tool, in
  any language, can consume it without a library.

## Licence gate

- **Allowed**: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, CC0-1.0.
- **Rejected**: the SonarQube analyzer licence (SSALv1), the Semgrep Rules
  License v1.0, AGPL and GPL, proprietary and unknown licences.
- A rule that copies text from a rejected source fails the pipeline, even when
  its own licence field looks acceptable.

## Contribution flow

1. A contributor opens a pull request with the rule, its fixtures, its
   provenance and its licence.
2. The pipeline checks the schema, runs the fixtures, applies the licence gate,
   checks that identifiers are unique and generates the documentation.
3. A maintainer reviews it; security rules need two approvals.
4. The merge publishes a new pack version with its checksums and changelog.

## What a consumer needs (contract with testium)

- Download a pack by version, verify its checksum (and signature when
  present), and install it **outside** the analysed repository.
- Treat the catalogue version as part of the analysis cache key, so changing
  the pack invalidates cached analyses.
- Support pinning a version for offline use; a missing or unverifiable pack is
  an error, never a silent fallback.

## Non-goals

- No analysis engine, no execution of rules against a repository.
- No proprietary or non-redistributable content.
- No per-project configuration; that belongs to the consumer.

## Proposed layout

```text
testium-db/
├── README.md
├── rules/<language>/<id>.yml
├── rules/<language>/<id>.fixtures.yml
├── schema/            # machine-readable definition of the rule format
├── tools/             # validator, fixture runner, pack builder, doc generator
├── packs/             # built artifacts, or release assets
├── docs/
└── .github/workflows/ # continuous integration
```

## Decisions

- **Licence of the database:** Apache-2.0 for the tools, the schemas, the
  documentation and the seed rules; every rule still declares its own licence
  in its provenance block, and third-party contributions keep their declared
  allowed licence.
- **Hosting:** public on GitHub at
  <https://github.com/alfonsodg/testium-db>; issues and pull requests live
  there and published packs are attached to GitHub Releases.
- **Signing:** published packs carry a detached minisign signature of their
  `.sha256` checksum file, named
  `testium-db-<version>.tar.gz.sha256.minisig`. The public key is published at
  `keys/testium-db.pub` (fingerprint `DEC3EB8CC2763363`); the private key
  lives only as the `MINISIGN_SECRET_KEY` GitHub Actions secret of the
  repository, and the release workflow signs, verifies and publishes
  `SIGNATURE.json` provenance. See [`docs/RELEASES.md`](docs/RELEASES.md).
- **Mixed licences:** one pack may mix the allowed licences. The manifest
  records every rule's licence and a sorted `licences` summary, so a consumer
  can accept or refuse individual rules.
- **Precision data:** the precision programme publishes one `precision` value
  per rule in the rule file itself; the manifest repeats it per rule and
  `docs/RULES.md` (also inside the pack) renders it next to the rule. Empty
  means not measured yet.

See [`docs/DECISIONS.md`](docs/DECISIONS.md) for the full record and
[`docs/RELEASES.md`](docs/RELEASES.md) for the release and signing steps.

## Status

Implemented and validated:

- **Tools** (`tools/`, binary `testium-db`): validator, fixture runner, licence
  gate, pack builder and documentation generator, written against the
  `ast-grep` crates directly, with no dependency on testium.
- **Schemas** (`schema/`): the rule, fixtures and manifest formats as JSON
  Schema 2020-12 documents the validator enforces.
- **Seed content** (`rules/`): 90 rules — 30 Rust, 30 Python, 15 TypeScript and
  15 JavaScript — migrated from the testium catalogue with their fixtures and
  a provenance block; see [`docs/SEED.md`](docs/SEED.md).
- **Licence** (`LICENSE`): Apache-2.0.
- **Continuous integration** (`.github/workflows/ci.yml`): format, lint, tests,
  validation, licence gate, fixtures, generated documentation and a
  deterministic pack build on every change.

The repository is published at
<https://github.com/alfonsodg/testium-db>; the `main` branch carries the
validated catalogue and every pack version is a GitHub Release asset.

Documentation: [`CONTRIBUTING.md`](CONTRIBUTING.md) (how to propose a rule and
what the pipeline checks), [`docs/FORMAT.md`](docs/FORMAT.md) (the rule and pack
formats), [`docs/SYNC.md`](docs/SYNC.md) (how the rules are kept in step with
the testium catalogue), [`docs/LICENSES.md`](docs/LICENSES.md) (the gate and the
provenance rules), [`docs/DECISIONS.md`](docs/DECISIONS.md) (what was decided
where the specification was open, and what is still open for the user).

Run the checks with `cargo run -p tdb-cli -- validate`, `licence`, `fixtures`,
`docs` and `pack`.

## What to evaluate (the work list)

The database is organised by **family**. A rule declares its family through
`quality`, and its topics through `tags`. This section is the reference of
what the database is expected to cover, so that contributions and reviews
share one map.

### Families and topics

1. **Corrección (bugs)** — `quality: reliability`
   - error and exception handling: swallowed errors, bare catches, discarded
     results, panics and aborts in library code
   - resources: files, sockets, locks and guards not released; leaks
   - values: numeric conversions, overflow, comparisons, indices and bounds,
     mutable default arguments, duplicated keys
   - concurrency: shared mutable state, locks held across awaits, sleeps in
     async code, data races
   - time and retries: clocks, time zones, missing timeouts, unbounded retries

2. **Seguridad** — `quality: security`
   - injection: command, SQL, template, LDAP and path injection
   - dynamic code: `eval`, `new Function`, unsafe deserialisation
   - cryptography: weak hashes and ciphers, predictable randomness, disabled
     certificate verification
   - secrets: credentials and tokens written in code or configuration
   - permissions: world-writable files, permissive CORS, missing CSRF
     protection
   - output: unescaped output, XSS sinks, cleartext URLs
   - every security rule carries at least one CWE tag, and a `standards` block
     with a CWE identifier and an OWASP Top 10 category

3. **Mantenibilidad** — `quality: maintainability`
   - complexity and nesting, duplicated branches, unreachable code
   - naming and conventions, shadowed builtins, wildcard imports
   - size: oversized functions and files, dead code, stale comments
   - magic numbers and duplicated literals

4. **Rendimiento** — `quality: performance`
   - work inside loops, unnecessary allocations, repeated lookups
   - queries per item, blocking calls on an asynchronous path
   - expensive regular expressions and catastrophic backtracking

5. **Fiabilidad operativa** — `quality: reliability`
   - logging without context, silent failures, unvalidated configuration,
     irreversible migrations

### What is out of scope for a rule

- Dependency vulnerabilities: they belong to the dependency inventory, not to
  a pattern rule.
- Anything a formatter already fixes.
- Anything that needs type inference or cross-file dataflow: the engine does
  not have it yet, so such a rule would be imprecise.

### Seed plan

The first content of the database is testium's own catalogue, migrated as a
contribution:

- 90 original rules: 30 Rust, 30 Python, 15 TypeScript and 15 JavaScript.
- Each one enters with `provenance.original: true`, `provenance.licence:
  Apache-2.0` (testium is Apache-2.0) and `provenance.source` pointing at the
  testium repository and the commit.
- They were written from scratch for testium: this is a migration of our own
  work, not a copy of anybody else's.

Everything else enters through the contribution flow, with the licence gate
and the provenance block.

### What a contribution must prove

- The rule matches at least two positive cases and none of at least two
  negative cases.
- The rule is precise: a rule that matches almost everything is rejected in
  review even when its fixtures pass.
- The provenance names a real source and a licence from the allowlist.
