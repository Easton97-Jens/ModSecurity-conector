#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Build and run the Common Runtime concurrency harness (review item B1).
#
# Required: MODSECURITY_INCLUDE_DIR and MODSECURITY_LIB_DIR of the pinned
# libModSecurity build, and an absolute OUTPUT_ROOT (default: RUNNER_TEMP)
# outside the checkout. Optional: MODE=all|bench|tsan (default all),
# THREADS (default 4), TRANSACTIONS (default 300 per thread),
# TSAN_TRANSACTIONS (default 60 per thread), CC, CXX, TSAN_CC, TSAN_CXX.
#
# bench: optimized build; one JSON line per thread count.
# tsan:  -fsanitize=thread build; any race report fails the run.
# Both runs write the JSONL event log and verify its hash chain.
set -eu

script_dir=$(CDPATH='' cd "$(dirname "$0")" && pwd)
repo_root=$(CDPATH='' cd "$script_dir/../.." && pwd)
mode=${MODE:-all}
threads=${THREADS:-4}
transactions=${TRANSACTIONS:-300}
tsan_transactions=${TSAN_TRANSACTIONS:-60}
output_root=${OUTPUT_ROOT:-${RUNNER_TEMP:-}}
cc_bin=${CC:-cc}
cxx_bin=${CXX:-c++}

fail() {
    printf 'runtime concurrency: FAIL: %s\n' "$1" >&2
    exit 1
}

case "$mode" in all|bench|tsan) ;; *) fail "MODE must be all, bench or tsan" ;; esac
: "${MODSECURITY_INCLUDE_DIR:?MODSECURITY_INCLUDE_DIR is required}"
: "${MODSECURITY_LIB_DIR:?MODSECURITY_LIB_DIR is required}"
[ -f "$MODSECURITY_INCLUDE_DIR/modsecurity/modsecurity.h" ] || fail "missing libModSecurity headers"
[ -f "$MODSECURITY_LIB_DIR/libmodsecurity.so" ] || fail "missing libmodsecurity.so"
case "$output_root" in /*) ;; *) fail "OUTPUT_ROOT (or RUNNER_TEMP) must be an absolute path" ;; esac
case "$output_root/" in "$repo_root"/*) fail "OUTPUT_ROOT must be outside the checkout" ;; *) : ;; esac

run_root=$(mktemp -d "$output_root/runtime-concurrency.XXXXXX")
rules="$run_root/rules.conf"
cat > "$rules" <<'RULES'
SecRuleEngine On
SecRequestBodyAccess On
SecResponseBodyAccess On
SecRule REQUEST_URI "@streq /blocked" "id:1001,phase:1,deny,status:403,nolog"
SecRule REQUEST_HEADERS:User-Agent "@contains scanner" "id:1002,phase:1,deny,status:403,nolog"
SecRule ARGS "@rx (?i)select.+from" "id:1003,phase:2,deny,status:403,nolog"
SecRule RESPONSE_BODY "@contains never-present-marker" "id:1004,phase:4,pass,nolog"
RULES

# The Common runtime is its main file and its modules.
sources=""
for source in "$repo_root"/common/runtime/msconnector_runtime*.c "$repo_root"/common/src/*.c; do
    sources="$sources $source"
done

build() {
    label=$1
    compiler=$2
    linker=$3
    shift 3
    build_dir="$run_root/build-$label"
    mkdir -p "$build_dir"
    objects=""
    index=0
    for source in $sources "$script_dir/runtime_concurrency_bench.c"; do
        index=$((index + 1))
        object="$build_dir/object-$index.o"
        # shellcheck disable=SC2086
        $compiler -std=c17 -Wall -Wextra -Werror -pthread "$@" \
            -I"$repo_root" -I"$repo_root/common/include" -I"$repo_root/common/runtime" \
            -I"$MODSECURITY_INCLUDE_DIR" -c "$source" -o "$object"
        objects="$objects $object"
    done
    # shellcheck disable=SC2086
    $linker "$@" $objects -L"$MODSECURITY_LIB_DIR" -Wl,-rpath,"$MODSECURITY_LIB_DIR" \
        -lmodsecurity -pthread -o "$build_dir/runtime_concurrency_bench"
    printf '%s\n' "$build_dir/runtime_concurrency_bench"
}

verify_chain() {
    events_file=$1
    minimum_events=$2
    python3 -I - "$events_file" "$minimum_events" <<'PY'
import json, sys
path, minimum = sys.argv[1], int(sys.argv[2])
previous = 0
count = 0
with open(path, encoding="utf-8") as handle:
    for number, line in enumerate(handle, 1):
        record = json.loads(line)
        if record["previous_event_hash"] != previous or record["event_hash"] == 0:
            sys.exit(f"event hash chain broken at line {number}")
        previous = record["event_hash"]
        count += 1
if count < minimum:
    sys.exit(f"expected at least {minimum} events, found {count}")
print(f"event hash chain: {count} linked events")
PY
}

run_case() {
    label=$1
    binary=$2
    per_thread=$3
    events="$run_root/events-$label.jsonl"
    config="$run_root/runtime-$label.conf"
    printf 'enabled=on\nrules_file=%s\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=off\nuse_error_log=off\nevent_path=%s\n' \
        "$rules" "$events" > "$config"
    "$binary" "$config" "$threads" "$per_thread" > "$run_root/$label.jsonl"
    cat "$run_root/$label.jsonl"
    # Two of every three requests are blocked and each writes one event;
    # allowed requests without a rule match write none.
    blocked_per_thread=$((per_thread - (per_thread + 2) / 3))
    # The unmeasured warm-up round adds one single-thread round of events.
    expected=$blocked_per_thread
    count=1
    while [ "$count" -le "$threads" ]; do
        expected=$((expected + count * blocked_per_thread))
        count=$((count + 1))
    done
    verify_chain "$events" "$expected"
}

summary=""
if [ "$mode" = all ] || [ "$mode" = bench ]; then
    binary=$(build bench "$cc_bin" "$cxx_bin" -O2)
    run_case bench "$binary" "$transactions"
    summary="${summary}bench: $(tail -n 1 "$run_root/bench.jsonl")
"
fi
if [ "$mode" = all ] || [ "$mode" = tsan ]; then
    tsan_cc=${TSAN_CC:-clang}
    tsan_cxx=${TSAN_CXX:-clang++}
    binary=$(build tsan "$tsan_cc" "$tsan_cxx" -O1 -g -fsanitize=thread -fno-omit-frame-pointer)
    TSAN_OPTIONS="halt_on_error=1 exitcode=66 second_deadlock_stack=1${TSAN_OPTIONS:+ $TSAN_OPTIONS}" \
        run_case tsan "$binary" "$tsan_transactions"
    summary="${summary}tsan: no data race reported with up to $threads threads
"
fi
printf 'runtime concurrency: PASS\n%s' "$summary"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    fence='```'
    {
        printf '### Common Runtime concurrency\n\n'
        for label in bench tsan; do
            [ -f "$run_root/$label.jsonl" ] || continue
            printf '%s\n\n%stext\n' "$label" "$fence"
            cat "$run_root/$label.jsonl"
            printf '%s\n\n' "$fence"
        done
        printf '%stext\nruntime concurrency: PASS\n%s%s\n' "$fence" "$summary" "$fence"
    } >> "$GITHUB_STEP_SUMMARY"
fi
