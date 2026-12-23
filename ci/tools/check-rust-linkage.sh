#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Inspect the final native service binaries, independently of Cargo dependency
# metadata. A custom SDK must work without LD_LIBRARY_PATH/LD_PRELOAD assistance.
set -eu

fail() {
    printf 'rust linkage: FAIL: %s\n' "$1" >&2
    exit 1
}

[ "$#" -eq 1 ] || fail 'expected the absolute Cargo debug output directory'
artifact_root=$1
case "$artifact_root" in /*) ;; *) fail 'artifact directory must be absolute' ;; esac
for utility in readelf ldd realpath; do
    command -v "$utility" >/dev/null 2>&1 || {
        printf 'BLOCKED: rust linkage: required tool missing: %s\n' "$utility" >&2
        exit 77
    }
done

sdk_dir=${MODSECURITY_LIB_DIR:-}
expected_library=
if [ -n "$sdk_dir" ]; then
    case "$sdk_dir" in /*) ;; *) fail 'MODSECURITY_LIB_DIR must be absolute' ;; esac
    expected_library=$(realpath -e -- "$sdk_dir/libmodsecurity.so.3") || fail 'selected SDK library is missing'
fi

for name in engvoyext_proc envoy-ext-authz haproxy_spop_request haproxy_modsecurity_spoa lighttpd_stock_sidecar traefik_engine_service traefik_forwardauth_service; do
    artifact="$artifact_root/$name"
    [ -f "$artifact" ] || fail "final service artifact is missing: $name"
    dynamic=$(LC_ALL=C readelf -d -- "$artifact") || fail "cannot inspect final artifact: $name"
    printf '%s\n' "$dynamic" | grep -F 'Shared library: [libmodsecurity.so.3]' >/dev/null \
        || fail "final service does not depend on the native engine: $name"
    if [ -n "$sdk_dir" ]; then
        runpath=$(printf '%s\n' "$dynamic" | sed -n 's/^.*Library runpath: \[\(.*\)\]$/\1/p')
        case ":$runpath:" in
            *":$sdk_dir:"*) : ;;
            *) fail "final service RUNPATH does not include the selected SDK: $name" ;;
        esac
    fi
    loader=$(env -u LD_LIBRARY_PATH -u LD_PRELOAD LC_ALL=C ldd -- "$artifact") \
        || fail "loader inspection failed: $name"
    resolved=$(printf '%s\n' "$loader" | sed -n 's/^[[:space:]]*libmodsecurity\.so\.3 => \(.*\) (0x[0-9a-fA-F]*)$/\1/p')
    [ -n "$resolved" ] || fail "native engine was not resolved: $name"
    actual_library=$(realpath -e -- "$resolved") || fail "resolved engine is missing: $name"
    if [ -n "$expected_library" ] && [ "$actual_library" != "$expected_library" ]; then
        fail "loader selected a different engine library: $name"
    fi
    printf 'rust linkage: verified final service and engine selection: %s\n' "$name"
done
