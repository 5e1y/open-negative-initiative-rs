#!/usr/bin/env python3
"""Which workspace packages a Windows CI run tests: those the diff touches and every package that builds on
them or reads their files, so a run spends its minutes on what changed (`.github/workflows/ci.yml`).

Usage: ci-select.py <base-sha or "all"> [head-sha]; prints `others=`, `link=` and `shards=` lines for $GITHUB_OUTPUT.
"""

import json
import os
import re
import subprocess
import sys

# What no Windows build reads: a diff of these alone runs nothing.
NO_CODE = re.compile(r"^(docs/|tools/|scripts/(?!ci-select\.py$)|\.claude/|\.github/(?!workflows/ci\.yml$))|\.md$|^LICENSE$|^\.gitignore$")
# A path into another crate's folder, as a test or a build script reads it.
READS = re.compile(r"\.\./(?:\.\./)*(oni-[a-z0-9-]+)/")
# The architecture check and the catalogue walk every crate's sources.
READS_ALL = {"oni-core", "oni-i18n"}
# The phone link crates have their own job; the demo host is never tested.
OWN_JOB = {"oni-link", "oni-localsend", "oni-link-ffi", "oni-link-demo"}
# The studio is built on GPUI's Mac platform alone, so no Windows runner builds it.
MAC_ONLY = {"oni-studio"}
OTHER_SHARDS = 4


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def workspace():
    meta = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], check=True, capture_output=True, text=True).stdout)
    root = meta["workspace_root"].replace("\\", "/")
    dirs, deps, reads = {}, {}, {}
    for p in meta["packages"]:
        folder = os.path.dirname(p["manifest_path"].replace("\\", "/"))[len(root) + 1:]
        dirs[folder] = p["name"]
        deps[p["name"]] = {d["name"] for d in p["dependencies"] if d.get("path")}
        reads[p["name"]] = set()
    names = {os.path.basename(f): n for f, n in dirs.items()}
    for folder, name in dirs.items():
        for base, _, files in os.walk(os.path.join(root, folder)):
            if "/target" in base.replace("\\", "/"):
                continue
            for f in files:
                if not f.endswith(".rs"):
                    continue
                text = open(os.path.join(base, f), encoding="utf-8", errors="ignore").read()
                reads[name] |= {names[m] for m in READS.findall(text) if m in names and names[m] != name}
    for name in READS_ALL & set(reads):
        reads[name] |= set(dirs.values()) - {name}
    return dirs, deps, reads


def main():
    base = sys.argv[1]
    head = sys.argv[2] if len(sys.argv) > 2 else "HEAD"
    dirs, deps, reads = workspace()
    everything = set(dirs.values())
    if base == "all":
        touched, changed = everything, ["(all)"]
    else:
        changed = [f for f in git("diff", "--name-only", base, head).splitlines() if f]
        touched = set()
        for f in changed:
            if NO_CODE.search(f):
                continue
            owner = next((n for d, n in dirs.items() if f.startswith(d + "/")), None)
            if owner is None:
                # Cargo's files, the vendored crates, the workflow: every package builds on them.
                touched = everything
                break
            touched.add(owner)
    chosen = set(touched)
    grew = True
    while grew:
        more = {p for p, d in deps.items() if d & chosen} - chosen
        chosen |= more
        grew = bool(more)
    # A crate reading another's files is tested again, its dependents only if they build on what changed.
    chosen |= {p for p, r in reads.items() if r & chosen}
    tested = sorted(chosen - OWN_JOB - MAC_ONLY)
    shards = [{"kind": "other", "shard": i, "of": OTHER_SHARDS} for i in range(1, OTHER_SHARDS + 1)] if tested else []
    print(f"{len(changed)} files changed, {len(touched)} packages touched, {len(tested)} tested: {' '.join(tested)}", file=sys.stderr)
    print("others=" + " ".join(f"-p {p}" for p in tested))
    print("link=" + str(bool(chosen & OWN_JOB)).lower())
    print("shards=" + json.dumps(shards))


if __name__ == "__main__":
    main()
