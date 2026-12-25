# Merging

## An official update

Only when techneissa asks. The issue "What waits upstream" (written each day, [github-builds.md](github-builds.md)) says how
much waits, what clashes and which features it touches. In the repo, on `custom` with nothing uncommitted. Each step prints
what it did; none pushes.

1. `python3 -I fork/upstream.py steps 4` cuts what waits into four parts of about the same size and names the official commit
   each ends at. Take the parts one after the other, steps 2 to 5 for each: a part compiles and passes its tests before the
   next one starts. Under about 1,500 commits, one part is enough.
2. `python3 -I fork/upstream.py start <commit>`: a new branch `merge/upstream-<date>` with official's code up to that commit
   merged in. mergiraf (`brew install mergiraf`; set up by [merge-tool.sh](merge-tool.sh)) merges Rust, TOML and JSON by their
   structure. The dependency lines become official's plus the fork's own, the craft-libs block is written again,
   `Cargo.lock` is official's, refreshed. It stops before it changes anything when official moved craft-libs and the fork has
   no branch there yet ([craft-libs.md](craft-libs.md)).
3. Few clashes: settle them, commit. Many: `python3 -I fork/upstream.py lanes 5` splits them into five lists and writes
   `fork/merge-brief.md` from [merge-lanes.md](merge-lanes.md); one agent per lane, each on a branch from that commit, then
   merge the lanes back. The settled choices are in [merge-decisions.md](merge-decisions.md). A `Cargo.toml` that cargo cannot
   read (a clash left in it, a table that both sides added and that now stands there twice): fix it, commit, then
   `python3 -I fork/upstream.py settle`.
4. `python3 -I fork/upstream.py check`: markers, lost tests, the lock's craft-libs source, the fork's `mod` lines. Then
   `craft-i18n` at the commit in `craft-i18n.rev`, `cargo xtask parity`, and the build and tests of the crates the part
   touched (`fork/cargo.sh`), with `CRAFT_I18N_DIR` set to that checkout: without it the language tests do not run.
5. `python3 -I fork/upstream.py finish`: one merge commit in place of all the work in between, with the same files. Then
   `git switch custom && git merge --ff-only merge/upstream-<date>`. The next part starts from there.
6. After the last part: push once, and watch Fork CI until it is green.

rustup's stable compiler has to be GitHub's (`rustup update stable`), or its newer lints fail only there. No other build may
run on the Mac while it updates.

## Where the fork's code goes

What keeps an update quiet is that the fork adds files and leaves official's alone:

| The fork's | is in | read |
|---|---|---|
| translations | `fork/i18n/<locale>.tsv` | with official's catalog; official's wins ([i18n.md](i18n.md)) |
| craft-libs commit | the block at the end of `Cargo.toml`, from the next official update on | [craft-libs.md](craft-libs.md) |
| feature list | a `List:` line in the feature's own `fork/<slug>.md` | `fork/features.sh` prints them all |
| tests of a feature | the `## Tests` block of its `fork/<slug>.md` | `fork/tests.sh` |

The fork's own functions, types and tests sit in a child module of the official file they belong to, behind one
`mod fork;`: `cmd.rs` has `cmd/fork.rs` (or `cmd/fork/<topic>.rs`). The names come back into the official file as a list
(`use fork::{…}`), never as `fork::*`: a name official adds later then stops the build instead of hiding ours.
`fork/official-files.py --check` (Fork CI, and `upstream.py check`) fails on any other new `mod` line of the fork in an
official file. The older ones are in [official-files.txt](official-files.txt), which only shrinks.
