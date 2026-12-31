#!/usr/bin/env python3
"""Determine, sync, and commit the next SemVer version from Conventional Commits."""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ALLOWED_RELEASE_BRANCHES = {"master", "main"}


def run(*args: str, check: bool = True) -> str:
    res = subprocess.run(args, text=True, capture_output=True, check=check)
    return res.stdout.strip()


def write_outputs(version: str, tag: str, ref: str) -> None:
    out_path = os.environ.get("GITHUB_OUTPUT")
    lines = f"version={version}\ntag={tag}\nref={ref}\n"
    if out_path:
        with open(out_path, "a", encoding="utf-8") as f:
            f.write(lines)
    else:
        print(lines, end="")


def compute_next_version(current: str, last_tag: str) -> str:
    if not last_tag:
        print(f"No previous v* tag found, using initial version {current}")
        return current

    base = last_tag.lstrip("v").split("-", 1)[0].split("+", 1)[0]
    major, minor, patch = (int(x) for x in base.split(".")[:3])
    commits = run("git", "log", f"{last_tag}..HEAD", "--pretty=format:%s%n%b")
    if not commits.strip():
        reused = last_tag.lstrip("v")
        print(f"No new commits since {last_tag}, reusing {reused}")
        return reused

    if re.search(r"^(BREAKING CHANGE:|BREAKING-CHANGE:|[a-z]+(\([^)]+\))?!:)", commits, re.M):
        major, minor, patch, bump = major + 1, 0, 0, "major"
    elif re.search(r"^feat(\([^)]+\))?:", commits, re.M):
        minor, patch, bump = minor + 1, 0, "minor"
    else:
        patch, bump = patch + 1, "patch"

    new_version = f"{major}.{minor}.{patch}"
    print(f"Bumping {last_tag} -> v{new_version} ({bump})")
    return new_version


def sync_manifests(version: str) -> None:
    nsh_path = Path("nsh.json")
    data = json.loads(nsh_path.read_text(encoding="utf-8"))
    data["version"] = version
    nsh_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")

    cargo_path = Path("Cargo.toml")
    cargo = cargo_path.read_text(encoding="utf-8")
    cargo_new, count = re.subn(
        r'(?m)^(version\s*=\s*)"[^"]*"',
        rf'\1"{version}"',
        cargo,
        count=1,
    )
    if count != 1:
        sys.exit("Failed to update version in Cargo.toml")
    cargo_path.write_text(cargo_new, encoding="utf-8")

    lock_path = Path("Cargo.lock")
    if lock_path.exists():
        lock = lock_path.read_text(encoding="utf-8")
        lock_new, lock_count = re.subn(
            r'(?ms)(name = "nsh-app-yuan"\r?\nversion = )"[^"]*"',
            rf'\1"{version}"',
            lock,
            count=1,
        )
        if lock_count == 1:
            lock_path.write_text(lock_new, encoding="utf-8")
        else:
            print("warning: could not locate nsh-app-yuan version in Cargo.lock", file=sys.stderr)


def ensure_release_branch(ref_name: str, dry_run: bool) -> None:
    if dry_run or not ref_name:
        return
    if ref_name not in ALLOWED_RELEASE_BRANCHES:
        sys.exit(
            f"Refusing to release from branch '{ref_name}'; "
            f"allowed branches: {', '.join(sorted(ALLOWED_RELEASE_BRANCHES))}"
        )


def main() -> None:
    args = sys.argv[1:]
    ref_name = os.environ.get("GITHUB_REF_NAME", "")
    sha = os.environ.get("GITHUB_SHA", "") or run("git", "rev-parse", "HEAD")

    if "--sync" in args:
        idx = args.index("--sync")
        version = args[idx + 1]
        sync_manifests(version)
        return

    if "--commit" in args:
        idx = args.index("--commit")
        version = args[idx + 1]
        ensure_release_branch(ref_name, dry_run=False)
        tag = f"v{version}"

        run("git", "config", "user.name", "github-actions[bot]")
        run("git", "config", "user.email", "41898282+github-actions[bot]@users.noreply.github.com")

        sync_manifests(version)
        files = ["nsh.json", "Cargo.toml"]
        if Path("Cargo.lock").exists():
            files.append("Cargo.lock")
        if subprocess.run(["git", "diff", "--quiet", *files]).returncode != 0:
            run("git", "add", *files)
            run("git", "commit", "-m", f"chore(release): {tag} [skip ci]")
            run("git", "push", "origin", f"HEAD:{ref_name}")

        if subprocess.run(["git", "rev-parse", tag], capture_output=True).returncode != 0:
            run("git", "tag", tag)
            run("git", "push", "origin", tag)
        return

    dry_run = "--dry-run" in args
    ensure_release_branch(ref_name, dry_run=dry_run)
    current = json.loads(Path("nsh.json").read_text(encoding="utf-8"))["version"]
    last_tag = run("git", "describe", "--tags", "--abbrev=0", "--match", "v*", check=False)
    new_version = compute_next_version(current, last_tag)
    write_outputs(new_version, f"v{new_version}", sha)


if __name__ == "__main__":
    main()
