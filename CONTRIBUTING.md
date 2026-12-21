# Contributing a rule

Thank you for contributing knowledge to `testium-db`. This document says what a
contribution has to contain, what the pipeline checks, and what a reviewer
looks at.

## What a contribution contains

1. `rules/<language>/<id>.yml` — the rule.
2. `rules/<language>/<id>.fixtures.yml` — its cases: at least two the rule must
   match and at least two it must not match.
3. A provenance block that names a real source and a licence from the
   allowlist.

`<language>` is one of `rust`, `python`, `javascript`, `typescript`, and it has
to be one of the languages the rule declares. `<id>` is the identifier of the
rule, lowercase, and it is also the file name.

The formats are described in [`docs/FORMAT.md`](docs/FORMAT.md); the machine
readable definitions are in [`schema/`](schema).

## What belongs in the database

The database is organised by family, and a rule declares its family through
`quality`. The reference of what is expected is the section
*What to evaluate (the work list)* of the [README](README.md).

Out of scope for a rule — a contribution that needs one of these is rejected in
review:

- dependency vulnerabilities: they belong to the dependency inventory, not to
  a pattern rule;
- anything a formatter already fixes;
- anything that needs type inference or cross-file dataflow: the engine does
  not have it, so the rule would be imprecise.

Two more expectations that the pipeline cannot check for you:

- **Precision.** A rule that matches almost everything is rejected in review
  even when its fixtures pass. Prefer a narrower rule with a lower severity to
  a broad one that cries wolf.
- **Tags.** A security rule carries at least one `cwe-<number>` tag — the
  pipeline enforces this — and an OWASP tag when one applies.

## What the pipeline checks

- `schema.rule` — the rule file satisfies `schema/rule.schema.json`.
- `schema.fixtures` — the fixtures file satisfies
  `schema/fixtures.schema.json`, including two positive and two negative
  cases.
- `rule.parse`, `fixtures.parse` — the document is YAML the tools can read and
  follows the format.
- `rule.id_mismatch`, `rule.duplicate_id` — the identifier is the file name
  and is unique in the database.
- `rule.language_dir` — the rule sits in `rules/<language>/` and declares that
  language.
- `rule.core` — the ast-grep core compiles for every language the rule
  declares.
- `rule.security_cwe` — a security rule carries a `cwe-<number>` tag.
- `fixtures.missing`, `fixtures.orphan` — every rule has its fixtures and
  every fixtures file has its rule.
- `fixtures.rule_mismatch` — the fixtures declare the rule they belong to.
- `fixtures.duplicate_case`, `fixtures.language` — case names are unique and
  cases are written in a language the rule declares.
- `licence.rejected`, `licence.unknown` — the declared licence is in the
  allowlist.
- `licence.marker` — neither the rule nor its fixtures mention a rejected
  source.
- `provenance.source_licence`, `provenance.notes` — a rule that derives from
  another source declares the licence of that source and what changed.
- the fixture runner — every positive case matches at least once and no
  negative case matches.

The licence gate is described in [`docs/LICENSES.md`](docs/LICENSES.md).

## Running the checks locally

The tools need a Rust toolchain (1.100 or newer):

```bash
cargo test --workspace                      # the tests of the tools
cargo run -p tdb-cli -- validate            # format, identity, cores, provenance
cargo run -p tdb-cli -- licence             # the licence gate on its own
cargo run -p tdb-cli -- fixtures            # every rule against its fixtures
cargo run -p tdb-cli -- docs                # regenerate docs/RULES.md
cargo run -p tdb-cli -- pack                # build the pack into packs/
```

`docs/RULES.md` is generated: never edit it by hand, run `docs` and commit the
result. A pull request whose generated documentation is out of date fails the
pipeline.

Exit codes: `0` when everything passes, `1` when the catalogue has violations
or failing fixtures, `2` when a tool cannot work (a missing file, an unreadable
schema).

## Review

- A maintainer reviews every contribution.
- A rule with `quality: security` needs two approvals.
- The reviewer checks what the pipeline cannot: precision, the choice of
  severity and effort, and whether the rule belongs in the database at all.

## After the merge

A merge publishes a new pack version with its checksums and changelog. Bump
`version` in `catalogue.json` and add the entry to `CHANGELOG.md` in the same
pull request: versions are immutable, so a pack that is published is never
rebuilt with different content.
