#!/usr/bin/env python3
"""Keep the fork's modules out of official's files, so that official updates do not clash on them.

    python3 -I fork/official-files.py --check    fail when the rule below is broken (Fork CI runs this)
    python3 -I fork/official-files.py --shrink   drop the lines of fork/official-files.txt that no longer apply

In official's Rust files, a `mod` line of the fork is `mod fork;` and stands for all its modules there.
fork/official-files.txt names the cases that were there before this rule. It only shrinks: a case that is gone has to
leave the file.

It compares with official's version of each file and builds nothing. When the clone does not know official's `main` (a
CI checkout), it fetches what it needs from GitHub.
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "fork/official-files.txt"
OFFICIAL = "https://github.com/storytold/photocraft.git"

MOD = re.compile(r"^\s*(?:pub(?:\([^)]*\))? )?mod (\w+);", re.M)


def git(*args, cwd=ROOT, check=True):
    out = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if check and out.returncode != 0:
        sys.exit(f"official-files: git {' '.join(args[:3])}: {out.stderr.strip()}")
    return out.stdout.strip() if out.returncode == 0 else ""


def official_commit():
    """The official commit merged last: where this branch and official's `main` meet."""
    for line in git("config", "--get-regexp", r"^remote\..*\.url$", check=False).splitlines():
        key, url = line.split(None, 1)
        ref = f"refs/remotes/{key[len('remote.'):-len('.url')]}/main"
        if re.search(r"[:/]storytold/photocraft(\.git)?/?$", url) and git("rev-parse", "-q", "--verify", ref, check=False):
            return git("merge-base", "HEAD", ref)
    # Not known here: find it from the commits alone, in a scratch repo, then fetch that one commit's files.
    with tempfile.TemporaryDirectory() as tmp:
        git("init", "-q", "--bare", tmp)
        head = git("rev-parse", "HEAD")
        git("fetch", "-q", "--filter=tree:0", git("remote", "get-url", "origin"), f"{head}:refs/heads/fork", cwd=tmp)
        git("fetch", "-q", "--filter=tree:0", OFFICIAL, "main:refs/heads/official", cwd=tmp)
        base = git("merge-base", "fork", "official", cwd=tmp)
    git("fetch", "-q", "--no-tags", "--depth=1", OFFICIAL, base)
    return base


def at(commit, paths):
    """The text of each path at `commit`; a path it does not have is left out."""
    ask = "".join(f"{commit}:{p}\n" for p in paths).encode()
    data = subprocess.run(["git", "cat-file", "--batch"], cwd=ROOT, input=ask, capture_output=True, check=True).stdout
    texts, pos = {}, 0
    for path in paths:
        end = data.index(b"\n", pos)
        head, pos = data[pos:end].split(), end + 1
        if head[-1] == b"missing":
            continue
        size = int(head[2])
        texts[path] = data[pos : pos + size].decode("utf-8", "replace")
        pos += size + 1
    return texts


def cases(commit):
    """Every `mod` line of the fork in an official file, as a line of the list file."""
    changed = [p for p in git("diff", "--name-only", "--diff-filter=M", commit, "--", "*.rs").splitlines()]
    found = set()
    for path, theirs in at(commit, changed).items():
        ours = (ROOT / path).read_text(encoding="utf-8")
        found |= {f"mod {path} {name}" for name in set(MOD.findall(ours)) - set(MOD.findall(theirs)) if name != "fork"}
    return found


def main():
    if sys.argv[1:] not in (["--check"], ["--shrink"]):
        sys.exit(__doc__)
    commit = official_commit()
    if not commit:
        sys.exit("official-files: this branch shares no commit with official's main")
    lines = LIST.read_text(encoding="utf-8").splitlines()
    listed = {line for line in lines if line and not line.startswith("#")}
    found = cases(commit)
    if sys.argv[1] == "--shrink":
        gone = listed - found
        LIST.write_text("".join(f"{line}\n" for line in lines if line not in gone), encoding="utf-8")
        print(f"official-files: dropped {len(gone)} cases that are gone, {len(listed) - len(gone)} left")
        return
    problems = []
    for case in sorted(found - listed):
        _, path, name = case.split(" ", 2)
        problems.append(f"{path}: the fork's `mod {name};` goes under that file's `mod fork;` (fork/merging.md)")
    for case in sorted(listed - found):
        problems.append(f"fork/official-files.txt: `{case}` is gone from the code: run fork/official-files.py --shrink")
    for problem in problems:
        print(f"  - {problem}")
    if problems:
        sys.exit(f"official-files: {len(problems)} problem(s) against official {commit[:9]}")
    print(f"official-files: OK against official {commit[:9]} ({len(listed)} older cases left in fork/official-files.txt)")


if __name__ == "__main__":
    main()
