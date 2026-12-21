# The seed catalogue

The first content of the database is the rule catalogue of testium, migrated as
a contribution, exactly as the seed plan of the [README](../README.md) says.

## What was migrated

| Language | Rules | Fixtures |
| --- | --- | --- |
| `rust` | 30 | 30 |
| `python` | 30 | 30 |
| `typescript` | 15 | 15 |
| `javascript` | 15 | 15 |
| **Total** | **90** | **90** |

Every rule and every fixtures file was copied without changing its content,
and each rule received a provenance block:

```yaml
provenance:
  source: "https://scovil.labtau.com/ccvass/testium/-/blob/<commit>/crates/testium-rules/catalog/<language>/<id>.yml"
  author: "testium contributors"
  licence: Apache-2.0
  original: true
```

The rules were written from scratch for testium, which is Apache-2.0, so they
enter this database as original work with a permissive licence.

## Where it comes from

- Repository: `https://scovil.labtau.com/ccvass/testium`
- Commit: `20edc8dc7c37a6b1ec68d671926527c1cc5b3c7e`
- Path in that commit: `crates/testium-rules/catalog/<language>/<id>.yml`

The `source` of every rule points at the file in that commit, so a reviewer can
compare the two texts.

## How it was migrated

The migration was done once, by a throwaway script that copied the files and
appended the provenance block. The script is **not** part of this repository:
it needs a local checkout of testium, and nothing in this project may depend on
testium or on anything that only works inside the organisation. The record
above — repository, commit, path and the provenance block — is what makes the
migration reproducible by hand.

If the migration is repeated later, do it the same way and record the new
commit here.

## What the migration did not change

- Rule metadata, rule cores, constraints, utils and overrides: unchanged.
- Fixtures: unchanged, including their `language` and `code`.
- Identifiers and file names: unchanged, so a consumer that already knows the
  testium identifiers keeps working.

## What a consumer should know

The rules of this database carry a `provenance` block that the strict rule
loader of testium does not accept today; see the compatibility note in
[`DECISIONS.md`](DECISIONS.md).
