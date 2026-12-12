#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Build and run the Common unit tests and Parent connector regressions
# (decoder and native P4 observation controls).
#
# Required: MODSECURITY_INCLUDE_DIR and MODSECURITY_LIB_DIR of the pinned
# libModSecurity build, and an absolute OUTPUT_ROOT (default: RUNNER_TEMP)
# outside the checkout. Optional: MODE=all|plain|asan (default all), CC.
# CI uses GCC. Clang's -Wconversion also reports enum-to-int sign changes in
# existing HAProxy sources, so the HAProxy SPOP test needs GCC.
#
# plain: optimized build with -Wconversion.
# asan:  AddressSanitizer and UndefinedBehaviorSanitizer build; any report
#        fails the run.
#
# Tests (repository-relative, without .c):
#
# common/tests/runtime_companion_capacity_test
#                                   response companion pending and total
#                                   limits (default and configured), the
#                                   response_companion_* runtime keys,
#                                   rejection counters, warning line
# common/tests/http_authorization_request_test
#                                   Common authorization request parser:
#                                   request line, headers, body framing, URI
#                                   override, duplicates and Host
# connectors/traefik/tests/traefik_engine_protocol_test
#                                   Traefik native engine protocol: frame
#                                   header, BEGIN, RESPONSE_HEADERS, OUTCOME
# connectors/haproxy/tests/haproxy_spop_payload_test
#                                   HAProxy SPOP decoders: varint, HELLO,
#                                   NOTIFY arguments
# connectors/haproxy/tests/haproxy_p4_match_event_test
#                                   native P4 snapshot/event API, optional
#                                   logged-rule-ID API enabled and disabled
# connectors/haproxy/tests/haproxy_spop_p4_eos_test
#                                   real SPOP EOS task, event writer and
#                                   sticky sink-error cleanup in both APIs
set -eu

script_dir=$(CDPATH='' cd "$(dirname "$0")" && pwd)
repo_root=$(CDPATH='' cd "$script_dir/../.." && pwd)
mode=${MODE:-all}
output_root=${OUTPUT_ROOT:-${RUNNER_TEMP:-}}
cc_bin=${CC:-cc}

fail() {
    printf 'common unit tests: FAIL: %s\n' "$1" >&2
    exit 1
}

case "$mode" in all|plain|asan) ;; *) fail "MODE must be all, plain or asan" ;; esac
: "${MODSECURITY_INCLUDE_DIR:?MODSECURITY_INCLUDE_DIR is required}"
: "${MODSECURITY_LIB_DIR:?MODSECURITY_LIB_DIR is required}"
[ -f "$MODSECURITY_INCLUDE_DIR/modsecurity/modsecurity.h" ] || fail "missing libModSecurity headers"
[ -f "$MODSECURITY_LIB_DIR/libmodsecurity.so" ] || fail "missing libmodsecurity.so"
case "$output_root" in /*) ;; *) fail "OUTPUT_ROOT (or RUNNER_TEMP) must be an absolute path" ;; esac
case "$output_root/" in "$repo_root"/*) fail "OUTPUT_ROOT must be outside the checkout" ;; *) : ;; esac

run_root=$(mktemp -d "$output_root/common-unit.XXXXXX")
sources="$repo_root/common/runtime/msconnector_runtime.c"
for source in "$repo_root"/common/src/*.c; do
    sources="$sources $source"
done
tests="common/tests/runtime_companion_capacity_test
common/tests/http_authorization_request_test
connectors/traefik/tests/traefik_engine_protocol_test
connectors/haproxy/tests/haproxy_spop_payload_test
connectors/haproxy/tests/haproxy_p4_match_event_test
connectors/haproxy/tests/haproxy_spop_p4_eos_test"

# Connector sources each test links besides the Common sources. The Traefik
# test includes the connector translation unit it exercises; the HAProxy test
# links the SPOP runtime modules (every module, not the main file).
test_sources() {
    case "$1" in
        traefik_engine_protocol_test)
            printf '%s\n' "$repo_root/connectors/profile_registry.c"
            ;;
        haproxy_spop_payload_test)
            printf '%s\n' \
                "$repo_root"/connectors/haproxy/src/haproxy_spop_runtime_*.c \
                "$repo_root/connectors/haproxy/src/haproxy_modsecurity_binding.c" \
                "$repo_root/connectors/haproxy/src/haproxy_modsecurity_mapper.c" \
                "$repo_root/connectors/haproxy/src/haproxy_spop_response_companion_backend.c" \
                "$repo_root/common/runtime/response_companion_transport.c" \
                "$repo_root/common/runtime/response_companion_client.c" \
                "$repo_root/connectors/profile_registry.c"
            ;;
        *)
            ;;
    esac
}

build() {
    label=$1
    test_path=$2
    test_name=${test_path##*/}
    shift 2
    build_dir="$run_root/build-$label"
    extra_sources=$(test_sources "$test_name")
    case "$test_name" in
        haproxy_p4_match_event_test|haproxy_spop_p4_eos_test)
            set -- "$@" -ffunction-sections -fdata-sections -Wl,--gc-sections
            ;;
    esac
    mkdir -p "$build_dir"
    # shellcheck disable=SC2086
    $cc_bin -std=c17 -Wall -Wextra -Werror -Wconversion -pthread "$@" \
        -I"$repo_root" -I"$repo_root/common/include" -I"$repo_root/common/runtime" \
        -I"$MODSECURITY_INCLUDE_DIR" \
        "$repo_root/$test_path.c" $sources $extra_sources \
        -L"$MODSECURITY_LIB_DIR" -Wl,-rpath,"$MODSECURITY_LIB_DIR" \
        -lmodsecurity -pthread -o "$build_dir/$test_name"
    printf '%s\n' "$build_dir/$test_name"
}

run_test() {
    label=$1
    test_name=$2
    binary=$3
    work="$run_root/work-$label-$test_name"
    output="$run_root/$label-$test_name.out"
    mkdir -m 700 "$work"
    if ! "$binary" "$work" > "$output" 2>&1; then
        cat "$output" >&2
        fail "$label $test_name"
    fi
    cat "$output"
    summary="${summary}$label: $test_name passed
"
}

run_mode() {
    mode_label=$1
    shift
    for test_path in $tests; do
        case "${test_path##*/}" in
            haproxy_p4_match_event_test|haproxy_spop_p4_eos_test)
                for api in without-rule-ids with-rule-ids; do
                    if [ "$api" = with-rule-ids ]; then
                        binary=$(build "$mode_label-$api" "$test_path" "$@" \
                            -DHAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS=1)
                    else
                        binary=$(build "$mode_label-$api" "$test_path" "$@")
                    fi
                    run_test "$mode_label-$api" "${test_path##*/}" "$binary"
                done
                ;;
            *)
                binary=$(build "$mode_label" "$test_path" "$@")
                run_test "$mode_label" "${test_path##*/}" "$binary"
                ;;
        esac
    done
}

summary=""
if [ "$mode" = all ] || [ "$mode" = plain ]; then
    run_mode plain -O2
fi
if [ "$mode" = all ] || [ "$mode" = asan ]; then
    ASAN_OPTIONS="halt_on_error=1 detect_leaks=1${ASAN_OPTIONS:+ $ASAN_OPTIONS}"
    UBSAN_OPTIONS="halt_on_error=1 print_stacktrace=1${UBSAN_OPTIONS:+ $UBSAN_OPTIONS}"
    export ASAN_OPTIONS UBSAN_OPTIONS
    run_mode asan -O1 -g -fsanitize=address,undefined \
        -fno-sanitize-recover=all -fno-omit-frame-pointer
fi
printf 'common unit tests: PASS\n%s' "$summary"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    fence='```'
    printf '### Common unit tests\n\n%stext\ncommon unit tests: PASS\n%s%s\n' \
        "$fence" "$summary" "$fence" >> "$GITHUB_STEP_SUMMARY"
fi
