#!/usr/bin/env python3
"""Weekly check: is a newer release out of what this repository follows?

Compares, from the repository root:
  * each crate named with --crate, as Cargo.lock resolves it, with the newest
    stable release on crates.io;
  * each release named in `[package.metadata.upstream]` of Cargo.toml
    (`mui`, `motion`), with the `latest` tag on npm;
  * with --paired-gpui, the `gpui` that the newest gpui-kit pins, with the
    `gpui` this crate resolves (the two must be one).

Writes a Markdown table to $GITHUB_STEP_SUMMARY (or stdout), then keeps one
open issue labelled `upstream` in step with it: opened or edited when
something is newer, closed when nothing is. DRY_RUN=1 prints the issue body
and calls no `gh`. PIN_OVERRIDE_<NAME>=<version> (name upper-cased, `-` and
`/` and `@` as `_`) replaces the version this repository is at, for testing.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tomllib
import urllib.request

USER_AGENT = "upstream-check (GitHub Actions)"
LABEL = "upstream"
TITLE = "Newer upstream releases"
# Keys of `[package.metadata.upstream]` and the npm package each one names.
NPM_PACKAGES = {"mui": "@mui/material", "motion": "motion"}


def get_json(url):
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def version_key(version):
    """The numeric release part, so 0.10.0 sorts after 0.9.1."""
    release = re.split(r"[-+]", version.strip().lstrip("=^~ "))[0]
    return tuple(int(part) for part in release.split(".") if part.isdigit())


def override(name, version):
    key = "PIN_OVERRIDE_" + re.sub(r"[^A-Z0-9]", "_", name.upper()).strip("_")
    return os.environ.get(key, version)


def locked_versions(lock_path):
    with open(lock_path, "rb") as lock:
        packages = tomllib.load(lock).get("package", [])
    versions = {}
    for package in packages:
        # Only crates.io packages: a path or git copy is not a release.
        if "registry+" not in package.get("source", ""):
            continue
        versions.setdefault(package["name"], []).append(package["version"])
    return {name: max(found, key=version_key) for name, found in versions.items()}


def crates_io_latest(name):
    return get_json(f"https://crates.io/api/v1/crates/{name}")["crate"]["max_stable_version"]


def gpui_pinned_by(kit_version):
    deps = get_json(f"https://crates.io/api/v1/crates/gpui-kit/{kit_version}/dependencies")
    for dep in deps["dependencies"]:
        if dep["crate_id"] == "gpui" and dep["kind"] == "normal":
            return dep["req"].lstrip("=^~ ")
    return None


def npm_latest(package):
    return get_json(f"https://registry.npmjs.org/{package.replace('/', '%2f')}")["dist-tags"]["latest"]


def collect(args):
    rows = []  # (what, ours, latest, newer)
    locked = locked_versions("Cargo.lock")
    for name in args.crate:
        if name not in locked and not os.environ.get(f"PIN_OVERRIDE_{name.upper().replace('-', '_')}"):
            sys.exit(f"Cargo.lock has no crates.io package `{name}`")
        ours = override(name, locked.get(name, ""))
        latest = crates_io_latest(name)
        rows.append((f"crate `{name}`", ours, latest, version_key(latest) > version_key(ours)))

    if args.paired_gpui:
        kit = crates_io_latest("gpui-kit")
        wanted = gpui_pinned_by(kit)
        ours = override("gpui", locked.get("gpui", ""))
        if wanted:
            rows.append((f"`gpui` pinned by gpui-kit {kit}", ours, wanted, wanted != ours))

    with open("Cargo.toml", "rb") as manifest:
        upstream = tomllib.load(manifest).get("package", {}).get("metadata", {}).get("upstream", {})
    for key, ours in upstream.items():
        package = NPM_PACKAGES.get(key)
        if package is None:
            sys.exit(f"[package.metadata.upstream] names `{key}`, which this check does not know")
        ours = override(package, ours)
        latest = npm_latest(package)
        rows.append((f"npm `{package}`", ours, latest, version_key(latest) > version_key(ours)))
    return rows


def table(rows):
    lines = ["| What | This repository | Latest | |", "|---|---|---|---|"]
    for what, ours, latest, newer in rows:
        lines.append(f"| {what} | {ours} | {latest} | {'**newer**' if newer else 'current'} |")
    return "\n".join(lines)


def gh(*args):
    return subprocess.run(["gh", *args], check=True, capture_output=True, text=True).stdout


def sync_issue(newer, body):
    open_issues = json.loads(gh("issue", "list", "--label", LABEL, "--state", "open", "--json", "number", "--limit", "1"))
    number = str(open_issues[0]["number"]) if open_issues else None
    if newer:
        with open("upstream-issue.md", "w", encoding="utf-8") as file:
            file.write(body)
        if number:
            gh("issue", "edit", number, "--body-file", "upstream-issue.md")
            print(f"Updated issue #{number}")
        else:
            gh("label", "create", LABEL, "--force", "--color", "C5DEF5",
               "--description", "A newer release of something this repository follows")
            print(gh("issue", "create", "--title", TITLE, "--label", LABEL, "--body-file", "upstream-issue.md").strip())
    elif number:
        gh("issue", "close", number, "--comment", "Everything this repository follows is current again.")
        print(f"Closed issue #{number}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--crate", action="append", default=[], help="a crate to compare with crates.io")
    parser.add_argument("--paired-gpui", action="store_true", help="check gpui against the newest gpui-kit's pin")
    args = parser.parse_args()

    rows = collect(args)
    newer = [row for row in rows if row[3]]
    body = (
        "The weekly check (`.github/workflows/upstream.yml`) found newer releases.\n\n"
        + table(rows)
        + "\n\nA crate: raise the version, build, test and release. MUI or Motion: "
        "diff the upstream files the ported values cite (each value names its "
        "source file in a comment), carry what changed, then raise "
        "`[package.metadata.upstream]` in Cargo.toml.\n"
    )

    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    report = "## Upstream releases\n\n" + table(rows) + "\n"
    if summary:
        with open(summary, "a", encoding="utf-8") as file:
            file.write(report)
    print(report)

    if os.environ.get("DRY_RUN") == "1":
        print("DRY_RUN: issue would be " + ("opened or edited:\n\n" + body if newer else "closed if open"))
    else:
        sync_issue(bool(newer), body)


if __name__ == "__main__":
    main()
