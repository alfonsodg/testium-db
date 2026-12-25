#!/usr/bin/env python3
"""Copy the rules of the testium catalogue into this repository.

    tools/sync.py <testium checkout> [--ref <ref>] [--dry-run]

The script reads `crates/testium-rules/catalog/<language>/<id>.yml` of the
given testium checkout at the commit `--ref` resolves to, copies every field
the rule format of this repository supports, and rewrites `provenance.source`
so it points at that commit. It writes only the rule files it changes; the
fixtures are not touched. The procedure is documented in `docs/SYNC.md`.

It needs Python 3 and PyYAML, and it is a maintenance tool: nothing in the
build of this repository depends on it or on testium.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

import yaml

# Repository the rules come from, and the path of the catalogue inside it.
REPOSITORY = "https://scovil.labtau.com/ccvass/testium"
CATALOGUE = "crates/testium-rules/catalog"

# Top-level fields `schema/rule.schema.json` accepts. A rule of testium that
# declares anything else stops the sync: the field is neither copied nor
# dropped silently, it has to be added to the format on purpose.
SUPPORTED = {
    "id",
    "title",
    "message",
    "description",
    "severity",
    "quality",
    "languages",
    "tags",
    "effort",
    "status",
    "precision",
    "rule",
    "constraints",
    "utils",
    "transform",
    "overrides",
    "standards",
    "provenance",
}

# The `source` line of a provenance block, at any indentation.
SOURCE_LINE = re.compile(r"^(?P<indent>[ ]*)source:.*$", re.MULTILINE)


def git(checkout: Path, *arguments: str) -> subprocess.CompletedProcess[str]:
    """Run one git command in the testium checkout."""
    return subprocess.run(
        ["git", "-C", str(checkout), *arguments],
        capture_output=True,
        text=True,
    )


def split_provenance(text: str) -> tuple[str, str]:
    """Split a rule into the text before `provenance:` and the block itself."""
    lines = text.splitlines(keepends=True)
    starts = [index for index, line in enumerate(lines) if line.startswith("provenance:")]
    if len(starts) != 1:
        raise SystemExit("a rule has to carry exactly one top-level `provenance:` block")
    return "".join(lines[: starts[0]]), "".join(lines[starts[0] :])


def rewrite_source(block: str, source: str) -> str:
    """The provenance block of this repository, with its source replaced."""
    replaced, count = SOURCE_LINE.subn(
        lambda match: f'{match["indent"]}source: "{source}"', block, count=1
    )
    if count != 1:
        raise SystemExit("the provenance block of this repository has no `source:` line")
    return replaced


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("checkout", type=Path, help="local checkout of testium")
    parser.add_argument(
        "--ref",
        default="origin/develop",
        help="commit of testium to read (default: origin/develop)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="report what would change and write nothing",
    )
    arguments = parser.parse_args()

    root = Path(__file__).resolve().parent.parent
    resolved = git(arguments.checkout, "rev-parse", f"{arguments.ref}^{{commit}}")
    if resolved.returncode != 0:
        raise SystemExit(f"cannot resolve {arguments.ref}: {resolved.stderr.strip()}")
    commit = resolved.stdout.strip()

    changes: list[tuple[Path, str]] = []
    absent: list[str] = []
    read = 0
    for path in sorted((root / "rules").glob("*/*.yml")):
        if ".fixtures." in path.name:
            continue
        language, rule_id = path.parent.name, path.stem
        rule_path = f"{CATALOGUE}/{language}/{rule_id}.yml"
        shown = git(arguments.checkout, "show", f"{commit}:{rule_path}")
        if shown.returncode != 0:
            # The rule is gone from testium: the file stays as it is, and the
            # maintainer decides in its own change whether to deprecate or drop it.
            absent.append(f"{language}/{rule_id}")
            continue
        read += 1
        document = yaml.safe_load(shown.stdout)
        unsupported = sorted(set(document) - SUPPORTED)
        if unsupported:
            raise SystemExit(
                f"{language}/{rule_id} declares {', '.join(unsupported)}, which the rule format "
                "of this repository does not carry; extend schema/rule.schema.json or record the "
                "difference in docs/FORMAT.md before syncing"
            )

        current = path.read_text()
        body, _ = split_provenance(shown.stdout)
        _, block = split_provenance(current)
        source = f"{REPOSITORY}/-/blob/{commit}/{rule_path}"
        updated = body + rewrite_source(block, source)

        # The rewrite is text surgery: check that it still reads as the rule of
        # testium, with the provenance of this repository.
        provenance = dict(yaml.safe_load(block)["provenance"], source=source)
        expected = dict(document, provenance=provenance)
        if yaml.safe_load(updated) != expected:
            raise SystemExit(f"{language}/{rule_id} does not read back as the rule of testium")
        if updated != current:
            changes.append((path, updated))

    if not arguments.dry_run:
        for path, updated in changes:
            path.write_text(updated)

    print(f"testium {commit}")
    print(f"  rules read: {read}")
    note = " (dry run, nothing written)" if arguments.dry_run else ""
    print(f"  rules changed: {len(changes)}{note}")
    print(f"  rules absent from testium: {len(absent)}")
    for name in absent:
        print(f"    {name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
