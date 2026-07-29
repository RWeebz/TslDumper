#!/usr/bin/env python3
"""Compare deterministic TslGame version-surface snapshots."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any


def load_snapshot(path: Path) -> dict[str, Any]:
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, dict) or value.get("schema_version") != 1:
        raise ValueError(f"{path} is not a version-surface snapshot with schema 1")
    return value


def keyed(items: object, key: str) -> dict[str, dict[str, Any]]:
    if not isinstance(items, list):
        return {}
    result: dict[str, dict[str, Any]] = {}
    for item in items:
        if not isinstance(item, dict) or key not in item:
            continue
        result[str(item[key])] = item
    return result


def changed_records(
    before_items: object,
    after_items: object,
    key: str,
) -> dict[str, list[str]]:
    before = keyed(before_items, key)
    after = keyed(after_items, key)
    before_keys = set(before)
    after_keys = set(after)
    return {
        "added": sorted(after_keys - before_keys),
        "removed": sorted(before_keys - after_keys),
        "changed": sorted(
            item_key
            for item_key in before_keys & after_keys
            if before[item_key] != after[item_key]
        ),
    }


def file_transition(before: object, after: object) -> dict[str, object]:
    before_file = before.get("file", {}) if isinstance(before, dict) else {}
    after_file = after.get("file", {}) if isinstance(after, dict) else {}
    before_hash = before_file.get("sha256") if isinstance(before_file, dict) else None
    after_hash = after_file.get("sha256") if isinstance(after_file, dict) else None
    return {
        "changed": before_hash != after_hash,
        "before_sha256": before_hash,
        "after_sha256": after_hash,
    }


def compare(before: dict[str, Any], after: dict[str, Any]) -> dict[str, Any]:
    if before.get("root") != after.get("root"):
        raise ValueError(
            "snapshot roots differ: "
            f"{before.get('root')!r} != {after.get('root')!r}"
        )

    pattern_before = before.get("pattern_catalog", {})
    pattern_after = after.get("pattern_catalog", {})
    canonical_before = before.get("canonical_name_catalog", {})
    canonical_after = after.get("canonical_name_catalog", {})
    selections_before = before.get("offset_selections", {})
    selections_after = after.get("offset_selections", {})

    patterns = changed_records(
        pattern_before.get("entries", {}) if isinstance(pattern_before, dict) else {},
        pattern_after.get("entries", {}) if isinstance(pattern_after, dict) else {},
        "id",
    )
    sources = changed_records(
        before.get("source_surfaces", []),
        after.get("source_surfaces", []),
        "path",
    )
    fixtures = changed_records(
        before.get("fixtures", []),
        after.get("fixtures", []),
        "path",
    )
    git_before = set(str(value) for value in before.get("git_status", []))
    git_after = set(str(value) for value in after.get("git_status", []))

    result = {
        "schema_version": 1,
        "root": before.get("root"),
        "pattern_catalog": {
            **file_transition(pattern_before, pattern_after),
            "before_entry_count": (
                pattern_before.get("entry_count")
                if isinstance(pattern_before, dict)
                else None
            ),
            "after_entry_count": (
                pattern_after.get("entry_count")
                if isinstance(pattern_after, dict)
                else None
            ),
            **patterns,
        },
        "canonical_name_catalog": {
            **file_transition(canonical_before, canonical_after),
            "before_catalog_version": (
                canonical_before.get("catalog_version")
                if isinstance(canonical_before, dict)
                else None
            ),
            "after_catalog_version": (
                canonical_after.get("catalog_version")
                if isinstance(canonical_after, dict)
                else None
            ),
            "before_scope_count": (
                canonical_before.get("scope_count")
                if isinstance(canonical_before, dict)
                else None
            ),
            "after_scope_count": (
                canonical_after.get("scope_count")
                if isinstance(canonical_after, dict)
                else None
            ),
        },
        "offset_selections": file_transition(selections_before, selections_after),
        "source_surfaces": sources,
        "fixtures": fixtures,
        "git_status": {
            "added": sorted(git_after - git_before),
            "removed": sorted(git_before - git_after),
        },
    }
    result["summary"] = {
        "pattern_entries_changed": sum(len(patterns[k]) for k in patterns),
        "source_surfaces_changed": sum(len(sources[k]) for k in sources),
        "fixtures_changed": sum(len(fixtures[k]) for k in fixtures),
        "canonical_catalog_changed": result["canonical_name_catalog"]["changed"],
        "offset_selections_changed": result["offset_selections"]["changed"],
        "git_status_lines_added": len(result["git_status"]["added"]),
        "git_status_lines_removed": len(result["git_status"]["removed"]),
    }
    return result


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--output", type=Path, help="write JSON here instead of stdout")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    try:
        result = compare(load_snapshot(args.before), load_snapshot(args.after))
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    rendered = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        output = args.output.resolve()
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(rendered, encoding="utf-8", newline="\n")
        print(output)
    else:
        sys.stdout.write(rendered)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
