# Syncing with the testium catalogue

The seed rules of this database come from the rule catalogue of testium. This
document is the procedure that keeps them in step with it, and `tools/sync.py`
is its implementation. The script is a maintenance tool: nothing in the build,
the tests or the pack of this repository depends on it or on testium.

## What the sync reads

- A **local checkout of testium**, given as the first argument. It is read with
  `git show`, so nothing in the checkout has to be modified or checked out.
- A **ref** of that checkout, `--ref`, which defaults to `origin/develop`. The
  script resolves it to the full commit it names and reads the catalogue at
  **that commit**, never at a moving branch.
- The path `crates/testium-rules/catalog/<language>/<id>.yml` of that commit,
  for every rule file of this repository, `rules/<language>/<id>.yml`. The
  fixtures are **not** synced: they are part of the contribution and change
  through their own review.

```bash
tools/sync.py /path/to/testium --ref origin/develop --dry-run
tools/sync.py /path/to/testium --ref origin/develop
```

The script needs Python 3 and PyYAML. `--dry-run` reports what would change and
writes nothing.

## What it copies

Every top-level field of the rule file that the rule format of this repository
carries — `id`, `title`, `message`, `description`, `severity`, `quality`,
`languages`, `tags`, `standards`, `effort`, `status`, `precision`, `rule`,
`constraints`, `utils`, `transform` and `overrides` — is copied from testium,
with the text of the file kept as testium wrote it. A field testium adds that
this format does not carry **stops the sync** and writes nothing: the field is
neither copied nor dropped silently. The fix is to extend
`schema/rule.schema.json` when the shared format accepts the field, or to
record the difference in [`FORMAT.md`](FORMAT.md) with the reason.

## What it does with `provenance`

The provenance block belongs to this database, not to the testium file, so the
sync keeps the block of the rule it rewrites — `author`, `licence`, `original`
and, when they are declared, `source_licence` and `notes` — and replaces only
`source` with the URL of the file in the commit it just read:

```text
https://scovil.labtau.com/ccvass/testium/-/blob/<commit>/crates/testium-rules/catalog/<language>/<id>.yml
```

A rule whose content changed therefore points at the commit the new content
comes from, and a reviewer can compare the two texts at that commit. Because
the source carries the commit, a sync to a new commit rewrites `source` of
every rule it reads, whether or not the body changed.

## A rule that is no longer in testium

The script reports it under `rules absent from testium` and **leaves the file
untouched**. It never deletes a rule: a published pack is immutable, and
dropping knowledge is a decision, not a side effect of a sync. The maintainer
resolves it in its own change, either by setting `status: deprecated` — the
rule stays in the pack and a consumer can still pin it — or by removing the
rule and its fixtures with a new pack version and a `CHANGELOG.md` entry.

## After a sync

The sync writes rule files only. Everything else is the ordinary contribution
flow:

1. Bump `version` in `catalogue.json`; a published version is immutable, so the
   new content ships as a new version. Add its `CHANGELOG.md` entry.
2. Run the checks the pipeline runs, on the validation host:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo run --quiet -p tdb-cli -- validate
   cargo run --quiet -p tdb-cli -- licence
   cargo run --quiet -p tdb-cli -- fixtures
   cargo run --quiet -p tdb-cli -- docs
   git diff --exit-code docs/RULES.md
   cargo run --quiet -p tdb-cli -- pack --out packs
   ```

   `validate` has to report 0 violations, `licence` 0 violations and `fixtures`
   0 failures. A rule whose core changed in testium may stop matching the
   fixtures of this repository: that is a real failure, and the fixtures are
   updated in their own change, not by the sync.
3. Regenerate `docs/RULES.md` with `cargo run --quiet -p tdb-cli -- docs` and
   commit the result; the pipeline fails when the committed file does not match
   a fresh generation.
4. Build the pack twice and compare the bytes, then publish it as described in
   [`RELEASES.md`](RELEASES.md).

## Sync history

- `0.1.0` — `20edc8dc7c37a6b1ec68d671926527c1cc5b3c7`: the seed migration,
  see [`SEED.md`](SEED.md).
- `0.2.0` — `c799f98216fe6d5a8f517c95e26561fe09e72d90`: `precision` of 60
  rules, `status` of 30 rules and the `standards` block of 44 rules.
