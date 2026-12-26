# CI execution time

One cache opportunity in `.github/workflows/ci.yml`. The job starts without
a Cargo cache. Reusing an identical target directory saves 8.872063 seconds
of local execution in the following pair. This is gross savings for an
unchanged checkout. A 143 MiB target tree, cache upload and restore time,
and source changes can reduce or eliminate the gain on hosted runners.
Measure net time there before enabling caching. Key on OS, architecture,
toolchain and Cargo.lock. Exclude incremental output if transfer dominates.

| Command | Empty target at job start (s) | Reused target (s) |
| --- | ---: | ---: |
| `cargo clippy --locked --all-targets -- -D warnings` | 3.769838 | 0.092194 |
| `cargo test --locked --all-targets` | 5.433482 | 0.245401 |
| `cargo build --locked` | 0.036596 | 0.030258 |
| Total | 9.239916 | 0.367853 |

Run rows in order twice in Codex Cloud with Rust 1.100.1, Python 3.12.14,
`CARGO_TARGET_DIR=target/ci CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2`,
registry populated and tools installed. Wall times exclude queue and setup.
The final build reuses test artifacts and costs under 0.04 s.

PR cancellation by ref and a 20 minute job timeout are present. No Nix,
single-job flag, Python package installation or CI tool compilation.
Both actions use release tags matching actions.lock. Documentation only.

WORKFLOW_ACTIONS_LOCK_NEEDED: no
