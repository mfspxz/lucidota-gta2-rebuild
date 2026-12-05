#!/usr/bin/env python3
"""Backup Run 7 tree verification: compare the GitHub repo tree
(recursive) against locally computed git blob SHA-1s for both
carried trees + the repo README. Prints MATCH or the diffs."""
import hashlib, importlib.util, json, os, sys

spec = importlib.util.spec_from_file_location(
    "gh", "/home/hatch/workspace/custom-connectors/custom.github/bin/github_api.py")
gh = importlib.util.module_from_spec(spec); spec.loader.exec_module(gh)

REPO = "/repos/mfspxz/lucidota-gta2-rebuild"
TREES = [
    ("/home/hatch/workspace/rea-lab/recreation/gta2", "gta2"),
    ("/home/hatch/workspace/rea-lab/recreation/gta2-rebuild", "gta2-rebuild"),
]
SKIP_DIRS = {"target", ".git", "__pycache__"}

def blob_sha(data: bytes) -> str:
    return hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()

local = {}
for root, prefix in TREES:
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in sorted(filenames):
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, root)
            local[f"{prefix}/{rel}"] = blob_sha(open(full, "rb").read())

status, raw = gh.call("GET", f"{REPO}/git/trees/main?recursive=1")
assert status == 200, (status, raw[:200])
tree = json.loads(raw)["tree"]
remote = {e["path"]: e["sha"] for e in tree if e["type"] == "blob"}

missing = sorted(set(local) - set(remote))
extra = sorted(set(remote) - set(local) - {"README.md"})
mismatch = sorted(p for p in local if p in remote and local[p] != remote[p])
print(f"local files: {len(local)} (+README), remote blobs: {len(remote)}")
print(f"missing: {missing}")
print(f"extra (excluding README): {extra}")
print(f"mismatched: {mismatch}")
print("MATCH" if not missing and not extra and not mismatch else "NO MATCH")
sys.exit(0 if not missing and not extra and not mismatch else 1)
