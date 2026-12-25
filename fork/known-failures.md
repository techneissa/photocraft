# Known failures

## Tests that always fail on a Mac

[known-failures-mac.txt](known-failures-mac.txt) lists them: `<package> <test path>` on a line. `fork/cargo.sh test` leaves
them out and says how many, so a red test there is a new failure and nobody has to prove that it is not theirs
([known_failures_mac.py](known_failures_mac.py)). To see whether one passes now, name it in full:
`fork/cargo.sh test -p <package> --lib -- --exact <test path>`.

Test a whole package with `fork/cargo.sh nextest run --override-version-check -p <package>`: each test gets a program
of its own, as in Fork CI. `cargo test` runs them in one program, where some tests of `photocraft-format`,
`photocraft-compose` and `photocraft-automation` spoil each other's scratch files and fail.

The list only shrinks. `fork/cargo.sh` refuses to test, and Fork CI fails, when a line was added: a test that starts to fail
is fixed. When a listed test passes, its line goes. A test that fails only now and then is no case for the list: it gets an
issue.

## What Fork CI skips

Fork CI (Linux) skips the tests and steps listed in [known-failures.txt](known-failures.txt), one per line, with why.

- `docs/scorecard.md` stays as official has it, so updates don't clash on it. The fork's own settings and crates make
  `cargo xtask scorecard --check` and the xtask test `scorecard::tests::staleness_check_and_determinism` see it as stale.
