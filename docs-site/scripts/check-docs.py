#!/usr/bin/env python3
"""Audit the active documentation for stale versions, old names, and missing examples.

The historical documents (rename plan, 0.4/0.5 migrations, release QA snapshots) keep
their original text; every current guide, reference, recipe, and README is checked.

    python3 docs-site/scripts/check-docs.py
"""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SITE = ROOT / "docs-site"

# Files whose text is a historical record. They are still useful, but they must not be
# rewritten to the current version as if they described it.
HISTORICAL = {
    "docs/FIX_PLAN.md",
    "docs/CORE_QA.md",
    "docs/CORE_SPEC.md",
    "docs/RENAME_CRISOL.md",
    "docs/MIGRATION_0.4.md",
    "docs/MIGRATION_0.5.md",
    "docs-site/reference/changelog.md",
    "docs-site/reference/migration-0.4.md",
    "docs-site/reference/benchmarks.md",
}

# Directories that are documentation, not generated output or dependencies.
SECTIONS = ["guide", "app", "components", "charts", "theming", "recipes", "reference"]

def current_versions() -> dict[str, str]:
    root = tomllib.load(open(ROOT / "Cargo.toml", "rb"))
    versions = {"crisol": root["package"]["version"]}
    for path in (ROOT / "crates").glob("*/Cargo.toml"):
        manifest = tomllib.load(open(path, "rb"))
        package = manifest.get("package")
        if package and package["name"].startswith("crisol"):
            versions[package["name"]] = package["version"]
    return versions

VERSIONS = current_versions()
# A doc may show a major/minor pin (for example `crisol = "1.13"`) instead of a patch.
EXPECTED = {
    name: ".".join(version.split(".")[:2])
    for name, version in VERSIONS.items()
}
EXPECTED["crisol-core"] = ".".join(VERSIONS["crisol-core"].split(".")[:2])
EXPECTED["crisol-chem-core"] = "1.0"
EXPECTED["crisol-chem2d"] = "1.0"
EXPECTED["crisol-mol3d"] = "1.0"
EXPECTED["crisol-extension-sdk"] = "1.11"

DEPENDENCY = re.compile(
    r"(?P<name>crisol(?:-[a-z0-9-]+)?)\s*=\s*"
    r"(?:\{[^}\n]*?version\s*=\s*)?\"(?P<version>[0-9]+\.[0-9]+(?:\.[0-9]+)?)\""
)
LOCAL_LINK = re.compile(r"\]\((/[^)\s#]*)(?:#[^)]*)?\)")
PAGE_CODE = re.compile(r"^```(?:rust|toml|bash|json|text|ts|c|wit)", re.MULTILINE)

failures: list[str] = []


def fail(message: str) -> None:
    failures.append(message)


def active_pages() -> list[Path]:
    pages = [
        ROOT / "README.md",
        ROOT / "HANDOFF.md",
        ROOT / "docs-site/README.md",
        ROOT / "VERSIONING.md",
        ROOT / "SUPPORT.md",
        ROOT / "SECURITY.md",
        ROOT / "CONTRIBUTING.md",
        ROOT / "skills/crisol/SKILL.md",
    ]
    for section in SECTIONS:
        pages.extend(sorted((SITE / section).glob("*.md")))
    pages.extend(sorted((ROOT / "docs").glob("*.md")))
    return [p for p in pages if p.is_file() and p.relative_to(ROOT).as_posix() not in HISTORICAL]


def slug_for(page: Path) -> str:
    rel = page.relative_to(SITE)
    return "/" + rel.with_suffix("").as_posix()


def main() -> int:
    pages = active_pages()
    slugs = {slug_for(page).lstrip("/") for section in SECTIONS for page in (SITE / section).glob("*.md")}
    slugs |= {f"{slug}/index" for slug in list(slugs) if not slug.endswith("/index")}
    for page in pages:
        text = page.read_text(encoding="utf-8")
        rel = page.relative_to(ROOT).as_posix()
        if "egui-workbench" in text and page.name not in ("README.md", "HANDOFF.md"):
            fail(f"{rel}: old product name `egui-workbench` in an active document")
        for match in DEPENDENCY.finditer(text):
            name, version = match.group("name"), match.group("version")
            expected = EXPECTED.get(name)
            if expected and version != expected and not version.startswith(expected + "."):
                fail(f"{rel}: `{name} = \"{version}\"` (expected `{expected}`)")
        for link in LOCAL_LINK.finditer(text):
            target = link.group(1).strip("/")
            if target in ("", "index"):
                continue
            if target not in slugs and f"{target}/index" not in slugs:
                fail(f"{rel}: missing local page `/{target}`")
        if page.parent.name in SECTIONS and "reference" not in page.parts and not PAGE_CODE.search(text):
            fail(f"{rel}: no practical code example")

    docs_workflow = (ROOT / ".github/workflows/docs.yml").read_text(encoding="utf-8")
    for needle in ("workflow_dispatch", "workflow_call", "cargo xtask docs-check", "deploy-pages"):
        if needle not in docs_workflow:
            fail(f".github/workflows/docs.yml: missing `{needle}`")
    release = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
    if "uses: ./.github/workflows/docs.yml" not in release:
        fail(".github/workflows/release.yml: does not call the reusable docs workflow")

    if failures:
        print("docs-check: FAIL")
        for failure in failures:
            print(f"  - {failure}")
        print(f"docs-check: {len(failures)} issue(s)")
        return 1
    print(f"docs-check: PASS ({len(pages)} active pages, versions {EXPECTED['crisol']})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
