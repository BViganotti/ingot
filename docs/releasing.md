# Releasing

Ingot is a Rust workspace with a single user-facing binary (`ingot`) and library
crates. There is no CI pipeline; release checks are run locally.

## Pre-release checklist

```sh
cargo build --release
cargo test
cargo test --release
cargo run --release -p ingot-bench
cargo run --release -p ingot-fuzz -- --iterations 10000
cargo run --release --example make_parts
```

Then run the Studio scenario:

```sh
cd e2e
npm install
npx playwright test
```

## Versioning

The workspace version is `0.1.0`. Kernel crates share the version. A release
updates:

- `Cargo.toml` workspace package version;
- `CHANGELOG.md` with a dated section;
- `FINAL_REPORT.md` with the current LOC, commit count, test count, and
  benchmark record.

## Artifacts

The Studio assets are compiled into `ingot-studio` with `include_str!`; there is
no separate asset directory to ship. Example STL and G-code files are repository
fixtures, not runtime dependencies.

## Commit policy

Every commit builds and passes the test suite. Vertical slices are committed as
they become green. Planning files (`PLAN.md`, `REQUIREMENTS.md`,
`AGENT_PROMPT.md`) are local-only and ignored.

## Push policy

The repository is pushed to the configured GitHub remote. If no authenticated
remote is available, `PUSH.md` records the exact commands and the remote that
should be used. No workflow or CI files are added.
