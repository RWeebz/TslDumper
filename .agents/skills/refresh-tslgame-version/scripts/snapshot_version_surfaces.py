#!/usr/bin/env python3
"""Create a deterministic snapshot of TslGame version-sensitive repo surfaces."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError as exc:  # pragma: no cover - Python < 3.11
    raise SystemExit("snapshot_version_surfaces.py requires Python 3.11+") from exc


SURFACE_FILES = (
    "src/main.rs",
    "src/pinned_sdk.rs",
    "src/pattern_catalog.rs",
    "src/bootstrap.rs",
    "src/bootstrap_discovery.rs",
    "src/reflection_layout.rs",
    "src/names.rs",
    "src/gworld.rs",
    "src/live_capture.rs",
    "src/runtime_offsets.rs",
    "src/runtime_publication.rs",
    "src/capture_profile.rs",
    "src/canonical_names.rs",
    "src/sdk_dump.rs",
    "src/engine.rs",
    "src/game_version.rs",
)

FIXTURE_DIRS = (
    "tests/fixtures/pinned_sdk",
    "tests/fixtures/reflection_layout",
)


def sha256_bytes(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def file_record(root: Path, path: Path) -> dict[str, object]:
    data = path.read_bytes()
    return {
        "path": path.relative_to(root).as_posix(),
        "size": len(data),
        "sha256": sha256_bytes(data),
    }


def pattern_metrics(aob: str) -> dict[str, object]:
    tokens = aob.split()
    return {
        "sha256": sha256_bytes(aob.encode("ascii")),
        "bytes": len(tokens),
        "wildcards": sum(token == "??" for token in tokens),
    }


def unquote(value: str) -> str:
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    return value


def parse_pattern_catalog(path: Path) -> dict[str, object]:
    schema_version: int | None = None
    entries: list[dict[str, object]] = []
    current: dict[str, object] | None = None

    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        match = re.fullmatch(r"schema_version:\s*(\d+)", line)
        if match:
            schema_version = int(match.group(1))
            continue

        match = re.fullmatch(r"-\s+id:\s*(.+)", line)
        if match:
            if current is not None:
                entries.append(current)
            current = {"id": unquote(match.group(1))}
            continue

        if current is None:
            continue

        match = re.fullmatch(r"(target|decoder|aob|max_matches):\s*(.+)", line)
        if not match:
            continue
        key, raw_value = match.groups()
        if key == "max_matches":
            current[key] = int(raw_value)
        elif key == "aob":
            current["aob"] = pattern_metrics(unquote(raw_value))
        else:
            current[key] = unquote(raw_value)

    if current is not None:
        entries.append(current)

    by_target = Counter(str(entry.get("target", "missing")) for entry in entries)
    return {
        "schema_version": schema_version,
        "entry_count": len(entries),
        "by_target": dict(sorted(by_target.items())),
        "entries": entries,
    }


def parse_rust_surface(root: Path, relative: str) -> dict[str, object]:
    path = root / relative
    record = file_record(root, path)
    text = path.read_text(encoding="utf-8")
    record["named_constants"] = sorted(
        set(
            re.findall(
                r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+([A-Z][A-Z0-9_]*)\s*:",
                text,
            )
        )
    )

    aobs = []
    for name, value in re.findall(
        r'(?m)^\s*(?:pub\s+)?const\s+([A-Z][A-Z0-9_]*(?:AOB|PATTERN))\s*:[^=]+\=\s*"([^"]+)";',
        text,
    ):
        aobs.append({"name": name, **pattern_metrics(value)})
    if aobs:
        record["aob_constants"] = sorted(aobs, key=lambda item: str(item["name"]))
    return record


def toml_record(root: Path, relative: str) -> tuple[dict[str, object], dict[str, object]]:
    path = root / relative
    with path.open("rb") as handle:
        parsed = tomllib.load(handle)
    return file_record(root, path), parsed


def parse_offset_selections(path: Path) -> dict[str, object]:
    """Read the fields used by version snapshots from canonical Dumper YAML."""
    schema_version: int | None = None
    profile: str | None = None
    runtime_targets: list[str] = []
    reflection_selection_count = 0
    starred_selector_component_count = 0
    section: str | None = None

    for raw_line in path.read_text(encoding="utf-8").splitlines():
        if not raw_line.strip() or raw_line.lstrip().startswith("#"):
            continue
        if not raw_line.startswith((" ", "\t")):
            match = re.fullmatch(r"([a-z_]+):(?:\s*(.*))?", raw_line)
            if not match:
                raise ValueError(f"unsupported top-level selection YAML line: {raw_line!r}")
            section, raw_value = match.groups()
            raw_value = (raw_value or "").strip()
            if section == "schema_version":
                schema_version = int(raw_value)
            elif section == "profile":
                profile = unquote(raw_value)
            elif section == "runtime_targets" and raw_value not in {"", "[]"}:
                raise ValueError("runtime_targets must use canonical block-sequence YAML")
            continue

        if section == "runtime_targets":
            match = re.fullmatch(r"  -\s+(.+)", raw_line)
            if match:
                runtime_targets.append(unquote(match.group(1)))
            continue

        if section != "reflection":
            continue
        if re.fullmatch(r"  -\s+name:\s+.+", raw_line):
            reflection_selection_count += 1
        match = re.fullmatch(r"\s+(owner|property):\s+(.+)", raw_line)
        if match and unquote(match.group(2)).startswith("*"):
            starred_selector_component_count += 1

    if schema_version is None or profile is None:
        raise ValueError("selection YAML is missing schema_version or profile")
    return {
        "schema_version": schema_version,
        "profile": profile,
        "runtime_targets": runtime_targets,
        "reflection_selection_count": reflection_selection_count,
        "starred_selector_component_count": starred_selector_component_count,
    }


def git_status(root: Path) -> list[str]:
    completed = subprocess.run(
        ["git", "-C", str(root), "status", "--short"],
        check=False,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if completed.returncode != 0:
        return [f"git status unavailable: {completed.stderr.strip()}"]
    return completed.stdout.splitlines()


def build_snapshot(root: Path) -> dict[str, object]:
    required = [
        root / "pattern-catalog.yaml",
        root / "canonical-name-catalog.toml",
        root / "offset-selections.yaml",
        *(root / relative for relative in SURFACE_FILES),
    ]
    missing = [str(path) for path in required if not path.is_file()]
    if missing:
        raise FileNotFoundError("missing required surface(s): " + ", ".join(missing))

    catalog_path = root / "pattern-catalog.yaml"
    catalog = parse_pattern_catalog(catalog_path)
    catalog["file"] = file_record(root, catalog_path)

    canonical_file, canonical = toml_record(root, "canonical-name-catalog.toml")
    scopes = canonical.get("scopes", [])
    aliases = canonical.get("aliases", [])
    canonical_summary = {
        "file": canonical_file,
        "schema_version": canonical.get("schema_version"),
        "catalog_version": canonical.get("catalog_version"),
        "scope_count": len(scopes),
        "scopes": scopes,
        "alias_count": len(aliases),
        "alias_ids": sorted(str(alias.get("id")) for alias in aliases),
    }

    selections_path = root / "offset-selections.yaml"
    selections_summary = parse_offset_selections(selections_path)
    selections_summary["file"] = file_record(root, selections_path)

    fixtures = []
    for relative in FIXTURE_DIRS:
        directory = root / relative
        if directory.is_dir():
            fixtures.extend(
                file_record(root, path)
                for path in sorted(item for item in directory.rglob("*") if item.is_file())
            )

    return {
        "schema_version": 1,
        "root": root.as_posix(),
        "git_status": git_status(root),
        "pattern_catalog": catalog,
        "canonical_name_catalog": canonical_summary,
        "offset_selections": selections_summary,
        "source_surfaces": [parse_rust_surface(root, relative) for relative in SURFACE_FILES],
        "fixtures": fixtures,
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path.cwd(), help="repository root")
    parser.add_argument("--output", type=Path, help="write JSON here instead of stdout")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    root = args.root.resolve()
    try:
        snapshot = build_snapshot(root)
    except (FileNotFoundError, OSError, tomllib.TOMLDecodeError, ValueError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    rendered = json.dumps(snapshot, indent=2, sort_keys=True) + "\n"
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
