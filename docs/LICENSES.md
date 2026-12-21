# Licences and provenance

A knowledge base that mixes sources is only as clean as its weakest rule, so
the licence of every rule is explicit, machine-checked, and checked twice: once
on what the rule declares and once on what its text contains.

## The gate

**Allowed** — the licence declared by `provenance.licence` has to be one of:

`MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `CC0-1.0`.

Allowlisted identifiers are matched exactly, as SPDX writes them.

**Rejected** — everything else, with a specific reason for the ones we expect
to see:

| Declared licence | Why it is refused |
| --- | --- |
| `SSALv1`, `SSAL-1.0`, the SonarQube analyzer licence | not redistributable |
| `Semgrep Rules License v1.0` | not redistributable |
| `AGPL-*`, `GPL-*` | copyleft, not allowed |
| `proprietary`, `commercial`, `UNLICENSED`, `NONE` | cannot be redistributed |
| anything else | unknown licences are rejected |

A rule whose licence is refused fails with `licence.rejected`; a rule whose
licence is simply not in the allowlist fails with `licence.unknown`. Both stop
the pipeline.

## The rejected-source markers

A licence field is a claim; the text is evidence. The gate scans the **whole
text** of a rule file and of its fixtures file for markers of a rejected
source, listed in
[`policy/rejected-source-markers.txt`](../policy/rejected-source-markers.txt):

- literals, matched without regard to case — `sonarqube`, `sonarsource`,
  `semgrep`, `ssalv1`, …;
- regular expressions, written with an `re:` prefix — rule keys of the
  SonarQube analyzers such as `java:S1234`, Semgrep registry packs such as
  `p/owasp-top-ten`.

A match fails the rule with `licence.marker`, even when its own licence field
looks acceptable. The list is deliberately small and auditable: add a marker
when a new rejected source shows up, never to silence a single rule.

Because the scan covers the whole file, a rule that merely *mentions* a
rejected source fails too. Write rules that stand on their own.

## Provenance

Every rule carries a `provenance` block:

```yaml
provenance:
  source: "https://example.org/reference"
  author: "name or handle"
  licence: MIT
  original: true
```

- `original: true` — the text was written originally, for this database or for
  the project it was migrated from; it is not a copy of a rejected source.
  `source` still records where it comes from.
- `original: false` — the rule derives from another source. It then has to
  declare `source_licence`, which is checked against the same allowlist, and
  `notes`, which says what changed.

Both fields are required by the schema when `original` is `false`, and the
validator checks them (`provenance.source_licence`, `provenance.notes`).

## The licence of the database itself

This is still an open decision; Apache-2.0 is proposed. Until it is taken:

- there is no `LICENSE` file in the repository;
- the crates declare no licence and are marked `publish = false`, so nothing
  can be published to a registry by accident;
- every rule carries its own licence, which is what the pack manifest records.

## Open questions

- Whether a pack may mix licences or packs are split per licence. Today a pack
  mixes them: the manifest records the licence of every rule, so a consumer can
  filter or refuse what it does not accept.
- Whether packs are signed, and with which key and tooling.
