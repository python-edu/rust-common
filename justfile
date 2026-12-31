# Independent library build and tests; no application installation.
set windows-shell := ["powershell.exe", "-NoProfile", "-Command"]

default:
    @just --list

test:
    cargo test --locked --workspace --no-fail-fast
    cargo test --locked -p rust-common-search --no-default-features
    cargo test --locked -p rust-common-filesystem --no-default-features

build:
    cargo build --locked --workspace --release

benchmark:
    cargo run --locked --release -p rust-common-search --example benchmark -- 100 10000 100000 1000000

# Launch the independent graphical test application.
lab:
    cargo run --locked --release -p rust-common-test-lab --features gui --bin search-test-lab

# Run every category, fixed query and mode, without opening a window.
lab-auto:
    cargo run --locked --release -p rust-common-test-lab --bin auto -- 100 10000

# Optional much longer stress run; use after reviewing the normal suite.
lab-auto-large:
    cargo run --locked --release -p rust-common-test-lab --bin auto -- 100000 1000000

# Compare incremental and cold searches; assert identical results.
lab-incremental:
    cargo run --locked --release -p rust-common-search --example incremental -- 1000000


# Same prior strict/case policy for comparing with older million-name logs.
# The implementation is current; it is not the old binary.
lab-incremental-reference:
    cargo run --locked --release -p rust-common-search --example incremental -- 1000000 reference

# Edit one buffer while keeping a thousand project sources.
lab-words-revisions:
    cargo run --locked --release -p rust-common-words --example revisions

# Measure ranking/limit costs and assert unchanged result prefixes.
lab-ranking:
    cargo run --locked --release -p rust-common-search --example ranking -- 1000000

# Replay real home-directory cases from a local private manifest.
lab-home:
    cargo run --locked --release -p rust-common-test-lab --bin home-replay

# Same cases, no native fzf/fd comparison (quick engine-only iteration).
lab-home-fast:
    cargo run --locked --release -p rust-common-test-lab --bin home-replay -- --fast

# Fixed broad-regex and multi-term workload; no GUI or filesystem scan.
lab-quality:
    cargo run --locked --release -p rust-common-search --example quality -- 300000

# Public API reference for the five library crates (no GUI or dependencies).
api-docs:
    cargo doc --locked --no-deps -p rust-common-matching -p rust-common-search -p rust-common-filesystem -p rust-common-words -p rust-common-catalog

# Prepare only local Markdown and versioned Rustdoc; no SSH or server changes.
prepare-docs version:
    python3 scripts/portal-manual.py "{{version}}"


# Synthetic fixed-size native stream; compare complete result sets.
walk-benchmark:
    cargo run --locked --release -p rust-common-filesystem --example walk_bench -- 20000

# Measure .gitignore overhead and pruning using only fixed synthetic paths.
gitignore-benchmark:
    cargo run --locked --release -p rust-common-filesystem --example gitignore_bench -- 200

# Compare presenting eight final completions with and without source information.
words-source-benchmark:
    cargo run --locked --release -p rust-common-words --example source_info_bench
