#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Check and test the Rust workspace (root Cargo.toml).
#
# Required: cargo with rustfmt, and an absolute OUTPUT_ROOT (default:
# RUNNER_TEMP) outside the checkout; Cargo writes its build output to
# $OUTPUT_ROOT/rust-target and $OUTPUT_ROOT/rust-target-mock.
# An unset TMPDIR defaults to this validated output root for runtime fixtures.
#
# The engine backend links libModSecurity >= 3.0.18; the build refuses older
# headers. MODSECURITY_INCLUDE_DIR and MODSECURITY_LIB_DIR select that build;
# without them the build adapter tries pkg-config and then the system
# directories.
#
# Optional: MODE=all|engine|mock (default all), CLIPPY=auto|require|off
# (default auto: run clippy when it is installed, otherwise report it as
# skipped; require: fail when it is missing).
#
# engine: cargo fmt --check, all-target build, final ELF/loader inspection,
#         cargo test --workspace (libModSecurity backend), cargo doc with
#         warnings denied, clippy per CLIPPY
# mock:   FFI and HAProxy demonstration tests with the pure-Rust mock backend
set -eu

script_dir=$(CDPATH='' cd "$(dirname "$0")" && pwd)
repo_root=$(CDPATH='' cd "$script_dir/../.." && pwd)
mode=${MODE:-all}
clippy=${CLIPPY:-auto}
output_root=${OUTPUT_ROOT:-${RUNNER_TEMP:-}}

fail() {
    printf 'rust tests: FAIL: %s\n' "$1" >&2
    exit 1
}

blocked() {
    printf 'BLOCKED: rust tests: %s\n' "$1" >&2
    exit 77
}

case "$mode" in all|engine|mock) ;; *) fail "MODE must be all, engine or mock" ;; esac
case "$clippy" in auto|require|off) ;; *) fail "CLIPPY must be auto, require or off" ;; esac
case "$output_root" in /*) ;; *) fail "OUTPUT_ROOT (or RUNNER_TEMP) must be an absolute path" ;; esac
case "$output_root/" in "$repo_root"/*) fail "OUTPUT_ROOT must be outside the checkout" ;; *) : ;; esac
command -v cargo >/dev/null 2>&1 || blocked "cargo is not installed"
[ -d "$output_root" ] || fail "OUTPUT_ROOT does not exist: $output_root"

if [ "${TMPDIR+x}" != x ]; then
    TMPDIR=$output_root
    export TMPDIR
fi

manifest="$repo_root/Cargo.toml"

# Assert the reason for rejection as well as the exit status. A missing SDK,
# registry failure or compiler error must not masquerade as backend isolation.
reject_backend_selection() {
    backend_features=$1
    expected_error=$2
    selection_log="$output_root/rust-backend-${backend_features:-none}.log"
    if CARGO_TARGET_DIR="$output_root/rust-target-mock" \
        cargo check -p modsecurity-rs --no-default-features \
        --features "$backend_features" --locked --manifest-path "$manifest" \
        >"$selection_log" 2>&1; then
        fail "invalid backend selection succeeded: ${backend_features:-none}"
    else
        selection_status=$?
    fi
    if ! grep -F "$expected_error" "$selection_log" >/dev/null; then
        cat "$selection_log" >&2
        fail "backend selection failed for an unexpected reason: ${backend_features:-none}"
    fi
    printf 'rust tests: backend selection %s rejected (exit %s, expected)\n' \
        "${backend_features:-none}" "$selection_status"
}

if [ "$mode" != mock ]; then
    cargo fmt --version >/dev/null 2>&1 || blocked "rustfmt is not installed"
    printf 'rust tests: cargo fmt --check\n'
    cargo fmt --all --manifest-path "$manifest" -- --check

    printf 'rust tests: engine backend (cargo build --workspace --all-targets)\n'
    CARGO_TARGET_DIR="$output_root/rust-target" \
        cargo build --workspace --all-targets --locked --manifest-path "$manifest"

    printf 'rust tests: final service ELF and loader selection\n'
    sh "$script_dir/check-rust-linkage.sh" "$output_root/rust-target/debug"

    printf 'rust tests: engine backend (cargo test --workspace)\n'
    CARGO_TARGET_DIR="$output_root/rust-target" \
        cargo test --workspace --locked --manifest-path "$manifest"

    printf 'rust tests: cargo doc (warnings denied)\n'
    CARGO_TARGET_DIR="$output_root/rust-target" RUSTDOCFLAGS="-D warnings" \
        cargo doc --workspace --no-deps --locked --manifest-path "$manifest"

    if [ "$clippy" != off ]; then
        if cargo clippy --version >/dev/null 2>&1; then
            printf 'rust tests: cargo clippy\n'
            CARGO_TARGET_DIR="$output_root/rust-target" \
                cargo clippy --workspace --all-targets --locked --manifest-path "$manifest" -- -D warnings
        elif [ "$clippy" = require ]; then
            blocked "clippy is required but not installed"
        else
            printf 'rust tests: SKIPPED: clippy is not installed\n'
        fi
    fi
fi

if [ "$mode" != engine ]; then
    printf 'rust tests: mock backend (FFI and HAProxy fixtures)\n'
    CARGO_TARGET_DIR="$output_root/rust-target-mock" \
        cargo test -p modsecurity-rs -p modsecurity-connector-haproxy \
        --no-default-features --features mock --locked \
        --manifest-path "$manifest"

    reject_backend_selection engine,mock \
        'backend features `engine` and `mock` are mutually exclusive'
    reject_backend_selection '' 'select a backend feature: `engine` or `mock`'
fi

printf 'rust tests: PASS (mode %s)\n' "$mode"
