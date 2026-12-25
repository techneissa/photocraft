# GitHub builds the app

The workflow `.github/workflows/fork-build.yml` (Actions ▸ Fork build) builds on every push to `custom`, and runs by
hand. Nothing merges the official update on a schedule: it is merged only when techneissa asks. A hand run with the box
**merge** ticked first merges it into `custom` the same way the script does; a push never merges. Then it builds the Mac app with the
fonts of the official release (craft-fonts at `release.yml`'s `craft-fonts-ref`), and publishes it as the release
[`custom-build`](https://github.com/techneissa/photocraft/releases/tag/custom-build) (its notes name the commit).
The update script downloads it (above). A merge that clashes is left out: the run builds `custom` as it is and warns. The run pushes its merge with the secret `FORK_PUSH_TOKEN`, the fine-grained token "BuildCraft forks"
(Contents and Workflows: read and write): GitHub's own token may not push an official update that changes a
workflow file. Without the secret it uses GitHub's own token.

The workflow `.github/workflows/fork-ci.yml` (Actions ▸ Fork CI) runs the official Linux gate (the steps of
`cargo xtask ci`, through `fork/ci.sh`) on every push to `custom`, a merged official update included, but not on pull requests
(techneissa, 2026-11-03: a batch of PRs is merged and tested once), so the full suite runs on GitHub and not on this Mac (the fork is public, so GitHub's runners are free).
It skips the accepted failures in `fork/known-failures.txt`, so a red run is a new failure: fix it, or add the test
there with a `#` line saying why. A pull request tests only the packages it can affect (`fork/affected.py`: the
changed packages and every package that depends on them; a Markdown-only change runs no Rust checks; a change to
`Cargo.toml`, `Cargo.lock`, CI files or a file outside the packages tests everything); a push to `custom` always tests
the whole workspace.

It runs on ten machines at once (`--part 1/10` to `10/10`; the plan is `fork/affected.py`, printed by
`python3 -I fork/affected.py --full --summary`). Machine 1 runs only fmt, clippy, layers and the web check. Machine 2
tests the packages above engine-core (the top crate `engine` with panic_hunt, engine-paint, engine-vector, app, CLI,
automation, web), machines 3 and 4 the other packages, 5 and 6 engine-core's tests in halves, 7 to 10 ui-egui's tests
in quarters (the engine split of the 2026-11-27 official merge; the engine weights are estimates until a run measures them). Compiling is most of a
machine's time, so a package's tests are split only where they are long. Each machine runs its own doc tests.
The dependency cache is saved by one machine per cache name, and GitHub drops a cache unused for 7 days: the first run
after a quiet week or a large official merge compiles everything and is the slow one.

The official `CI` workflow (`ci.yml`, with Windows and web) is switched off in this fork (2026-11-02): it always
stopped at the scorecard check here, and the fork is Mac only. It calls techneissa's copy of the shared gate, `techneissa/craft-common-actions` (storytold's plus an `sccache`
input, on here, that also caches the workspace crates' compiled code; merged from storytold weekly, see FORK.md there).

The official project's other workflows (Docs, FreeBSD, Nix, Packaging lint, Perf nightly, Release, SonarCloud,
Windows arm64) are switched off in this fork: the official project runs them. A workflow the official project
adds later starts switched on; switch it off in Actions unless it is wanted here.

## No Mac was free

GitHub gives a build up when it finds no Mac within 15 minutes; the run then fails without a single step. The workflow
`.github/workflows/fork-build-again.yml` (Actions ▸ Fork build again) starts such a run again after ten minutes, at most four
times, and only while it builds the newest commit of `custom` ([no-mac.py](no-mac.py)). It waits on a Linux machine. After
that the run stays red: start it by hand (Actions ▸ Fork build ▸ Re-run). A build that had a Mac and failed is not started
again: read its log.

## What waits upstream

The workflow `.github/workflows/upstream-watch.yml` (Actions ▸ Upstream watch) runs once a day, and by hand. It writes the
issue **What waits upstream**: how many official changes wait, which known trouble spots they touch
(`fork/upstream-watch.json` lists them), which files would clash, which fork features those files belong to, and what looks
worth having. When neither side changed, it writes nothing. It never merges and pushes nothing: its token may only read the
code and write issues. It runs on a Linux machine. The page: `python3 -I fork/upstream-watch.py mine/custom origin/main`.
