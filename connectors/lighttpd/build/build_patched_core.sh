#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
set -eu

SCRIPT_DIR=$(CDPATH='' cd "$(dirname "$0")" && pwd)
CONNECTOR_DIR=$(CDPATH='' cd "$SCRIPT_DIR/.." && pwd)
REPO_ROOT=$(CDPATH='' cd "$CONNECTOR_DIR/../.." && pwd)
LIGHTTPD_VERSION=$(sh "$SCRIPT_DIR/read_version.sh")
BUILD_ROOT=${BUILD_ROOT:-${XDG_STATE_HOME:-${HOME:-/tmp}/.local/state}/ModSecurity-conector-build}
PATCHED_ROOT=${LIGHTTPD_PATCHED_ROOT:-$BUILD_ROOT/lighttpd-core-patched}
PATCHED_SOURCE_DIR=${LIGHTTPD_PATCHED_SOURCE_DIR:-$PATCHED_ROOT/lighttpd-$LIGHTTPD_VERSION}
CORE_BUILD_DIR=${LIGHTTPD_PATCHED_BUILD_DIR:-$PATCHED_ROOT/build-$LIGHTTPD_VERSION}
STAGE_ROOT=${LIGHTTPD_PATCHED_STAGE_DIR:-$PATCHED_ROOT/stage}
CORE_BIN=$STAGE_ROOT/bin/lighttpd
CORE_MANIFEST=$PATCHED_ROOT/patched-core-build-info.txt
AUTOGEN_LOG=$PATCHED_ROOT/autogen.log
CC_BIN=${CC:-cc}
MAKE_BIN=${MAKE:-make}
NM_BIN=${NM:-nm}
MAKE_JOBS=${LIGHTTPD_MAKE_JOBS:-2}
# 1 also builds mod_openssl, which HTTPS and HTTP/2 over TLS (ALPN) need.
WITH_OPENSSL=${LIGHTTPD_PATCHED_OPENSSL:-0}

blocked() {
    reason=$1
    printf 'lighttpd_patched_core_build: BLOCKED: %s\n' "$reason" >&2
    exit 77
}

manifest_value() {
    key=$1
    sed -n "s/^$key=//p" "$CORE_MANIFEST" | sed -n '1p'
}

sha256_file() {
    input_path=$1
    sha256sum "$input_path" | awk '{print $1}'
}

hook_abi_from_header() {
    header=$1
    awk '
        $1 == "#define" && $2 == "LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION" {
            if ($3 !~ /^[0-9]+$/) exit 1
            value=$3
            count++
        }
        END {
            if (count != 1) exit 1
            print value
        }
    ' "$header"
}

require_absolute_outside_checkout() {
    path=$1
    label=$2
    case "$path" in
        /*) ;;
        *) blocked "$label must be absolute: $path" ;;
    esac
    case "$(CDPATH='' cd "$path" 2>/dev/null && pwd 2>/dev/null || printf '%s' "$path")" in
        "$REPO_ROOT"|"$REPO_ROOT"/*)
            blocked "$label must not be inside the checkout: $path"
            ;;
        *) ;;
    esac
}

run_autogen() {
    autogen_mode=$1
    case "$autogen_mode" in
        direct)
            (cd "$PATCHED_SOURCE_DIR" && ./autogen.sh)
            ;;
        posix_sh)
            (cd "$PATCHED_SOURCE_DIR" && sh ./autogen.sh)
            ;;
        *)
            blocked "internal bootstrap mode is invalid: $autogen_mode"
            ;;
    esac
}

ensure_configure() {
    configure_script=$PATCHED_SOURCE_DIR/configure
    autogen_script=$PATCHED_SOURCE_DIR/autogen.sh

    [ -x "$configure_script" ] && return 0
    [ -f "$autogen_script" ] || blocked \
        "patched source configure script is missing or not executable: $configure_script; bootstrap script is missing: $autogen_script"

    if [ -x "$autogen_script" ]; then
        autogen_mode=direct
    else
        autogen_shebang=$(sed -n '1p' "$autogen_script")
        case "$autogen_shebang" in
            '#!/bin/sh'|'#!/usr/bin/env sh') autogen_mode=posix_sh ;;
            *)
                blocked "patched source autogen.sh is not executable and does not declare a supported POSIX shell: $autogen_script"
                ;;
        esac
    fi

    if : > "$AUTOGEN_LOG"; then
        :
    else
        blocked "could not create autogen bootstrap log: $AUTOGEN_LOG"
    fi

    if run_autogen "$autogen_mode" >"$AUTOGEN_LOG" 2>&1; then
        :
    else
        autogen_status=$?
        printf 'lighttpd_patched_core_build: autogen.sh output follows: %s\n' \
            "$AUTOGEN_LOG" >&2
        sed -n '1,160p' "$AUTOGEN_LOG" >&2
        blocked "autogen.sh bootstrap failed in $PATCHED_SOURCE_DIR with exit status $autogen_status; inspect $AUTOGEN_LOG for the missing bootstrap tool or upstream error"
    fi

    [ -x "$configure_script" ] || blocked \
        "autogen.sh completed in $PATCHED_SOURCE_DIR without an executable configure script: $configure_script"
}

verify_core() {
    [ -x "$CORE_BIN" ] || blocked "staged patched lighttpd binary is missing: $CORE_BIN"
    [ -f "$CORE_BUILD_DIR/config.h" ] || blocked "patched generated config.h is missing: $CORE_BUILD_DIR/config.h"
    hook_abi=$(hook_abi_from_header "$PATCHED_SOURCE_DIR/src/plugin.h") || \
        blocked "patched plugin ABI marker is missing or ambiguous in $PATCHED_SOURCE_DIR/src/plugin.h"
    [ "$hook_abi" = 3 ] || \
        blocked "patched core requires response-inspection hook ABI v3, found v$hook_abi"
    grep -Fq 'LIGHTTPD_MSCONNECTOR_PLUGIN_ABI_VERSION' "$PATCHED_SOURCE_DIR/src/plugin.h" || \
        blocked "patched plugin ABI formula is missing from $PATCHED_SOURCE_DIR/src/plugin.h"
    "$CORE_BIN" -v 2>&1 | grep -Fq "lighttpd/$LIGHTTPD_VERSION" || \
        blocked "staged binary does not report lighttpd/$LIGHTTPD_VERSION"
    for symbol in plugins_call_handle_request_body plugins_call_handle_response_body plugins_call_handle_response_abort http_chunk_msconnector_abort_response; do
        "$NM_BIN" -D "$CORE_BIN" | grep -Eq "[[:space:]][Tt][[:space:]]$symbol$" || \
            blocked "patched binary does not export required hook symbol: $symbol"
    done
}

[ -n "${LIGHTTPD_SOURCE_DIR:-}" ] || blocked "LIGHTTPD_SOURCE_DIR is required"
case "$MAKE_JOBS" in
    [1-9]|[1-9][0-9]*) ;;
    *) blocked "LIGHTTPD_MAKE_JOBS must be a positive integer" ;;
esac
case "$WITH_OPENSSL" in
    0|1) ;;
    *) blocked "LIGHTTPD_PATCHED_OPENSSL must be 0 or 1" ;;
esac
command -v "$CC_BIN" >/dev/null 2>&1 || blocked "missing C compiler: $CC_BIN"
command -v "$MAKE_BIN" >/dev/null 2>&1 || blocked "missing make command: $MAKE_BIN"
command -v "$NM_BIN" >/dev/null 2>&1 || blocked "missing nm command: $NM_BIN"
command -v sha256sum >/dev/null 2>&1 || blocked "missing sha256sum command"

require_absolute_outside_checkout "$BUILD_ROOT" "BUILD_ROOT"
require_absolute_outside_checkout "$PATCHED_ROOT" "LIGHTTPD_PATCHED_ROOT"
require_absolute_outside_checkout "$PATCHED_SOURCE_DIR" "LIGHTTPD_PATCHED_SOURCE_DIR"
require_absolute_outside_checkout "$CORE_BUILD_DIR" "LIGHTTPD_PATCHED_BUILD_DIR"
require_absolute_outside_checkout "$STAGE_ROOT" "LIGHTTPD_PATCHED_STAGE_DIR"
require_absolute_outside_checkout "$LIGHTTPD_SOURCE_DIR" "LIGHTTPD_SOURCE_DIR"

case "$PATCHED_SOURCE_DIR" in
    "$PATCHED_ROOT"/*) ;;
    *) blocked "LIGHTTPD_PATCHED_SOURCE_DIR must be below LIGHTTPD_PATCHED_ROOT" ;;
esac
case "$CORE_BUILD_DIR" in
    "$PATCHED_ROOT"/*) ;;
    *) blocked "LIGHTTPD_PATCHED_BUILD_DIR must be below LIGHTTPD_PATCHED_ROOT" ;;
esac
case "$STAGE_ROOT" in
    "$PATCHED_ROOT"/*) ;;
    *) blocked "LIGHTTPD_PATCHED_STAGE_DIR must be below LIGHTTPD_PATCHED_ROOT" ;;
esac

SOURCE_DIR=$(CDPATH='' cd "$LIGHTTPD_SOURCE_DIR" 2>/dev/null && pwd) || \
    blocked "LIGHTTPD_SOURCE_DIR is not accessible: $LIGHTTPD_SOURCE_DIR"
[ -f "$SOURCE_DIR/configure.ac" ] || blocked "LIGHTTPD_SOURCE_DIR is not a lighttpd source tree"
grep -Fq "AC_INIT([lighttpd],[$LIGHTTPD_VERSION]" "$SOURCE_DIR/configure.ac" || \
    blocked "patched core build is pinned to lighttpd $LIGHTTPD_VERSION"

BUILD_ROOT="$BUILD_ROOT" \
LIGHTTPD_SOURCE_DIR="$SOURCE_DIR" \
LIGHTTPD_PATCHED_SOURCE_DIR="$PATCHED_SOURCE_DIR" \
sh "$SCRIPT_DIR/apply_core_patch.sh" --apply

[ -f "$PATCHED_SOURCE_DIR/.msconnector-lighttpd-patch.sha256" ] || \
    blocked "patched source is missing its patch identity stamp"
PATCH_SHA256=$(sed -n '1p' "$PATCHED_SOURCE_DIR/.msconnector-lighttpd-patch.sha256")
case "$PATCH_SHA256" in
    ????????*) ;;
    *) blocked "patched source has an invalid patch identity stamp" ;;
esac

if [ -f "$CORE_MANIFEST" ]; then
    [ "$(manifest_value lighttpd_version)" = "$LIGHTTPD_VERSION" ] || \
        blocked "existing patched core manifest has an unexpected lighttpd version"
    [ "$(manifest_value patch_sha256)" = "$PATCH_SHA256" ] || \
        blocked "existing patched core was built with a different patch; clean $PATCHED_ROOT first"
    [ "$(manifest_value plugin_hook_abi)" = 3 ] || \
        blocked "existing patched core manifest does not prove response-inspection hook ABI v3"
    # A core manifest without this key comes from a build without OpenSSL.
    existing_openssl=$(manifest_value openssl)
    [ "${existing_openssl:-0}" = "$WITH_OPENSSL" ] || \
        blocked "existing patched core was built with LIGHTTPD_PATCHED_OPENSSL=${existing_openssl:-0}; clean $PATCHED_ROOT first"
    verify_core
    [ "$(manifest_value binary_sha256)" = "$(sha256_file "$CORE_BIN")" ] || \
        blocked "staged patched binary does not match its build manifest"
    printf 'lighttpd_patched_core_build: PASS mode=reused binary=%s patch_sha256=%s\n' \
        "$CORE_BIN" "$PATCH_SHA256"
    exit 0
fi

if [ -e "$CORE_BUILD_DIR" ] || [ -e "$STAGE_ROOT" ]; then
    blocked "incomplete patched build exists; inspect or remove managed directory: $PATCHED_ROOT"
fi

ensure_configure
mkdir -p "$CORE_BUILD_DIR"
set -- --prefix="$STAGE_ROOT" \
    --bindir="$STAGE_ROOT/bin" \
    --sbindir="$STAGE_ROOT/bin" \
    --libdir="$STAGE_ROOT/lib"
[ "$WITH_OPENSSL" = 0 ] || set -- "$@" --with-openssl
if [ -n "${LIGHTTPD_PATCHED_CFLAGS:-}" ]; then
    (cd "$CORE_BUILD_DIR" && \
        CC="$CC_BIN" CFLAGS="$LIGHTTPD_PATCHED_CFLAGS" "$PATCHED_SOURCE_DIR/configure" \
            "$@") >"$CORE_BUILD_DIR/configure.log" 2>&1
else
    (cd "$CORE_BUILD_DIR" && \
        CC="$CC_BIN" "$PATCHED_SOURCE_DIR/configure" \
            "$@") >"$CORE_BUILD_DIR/configure.log" 2>&1
fi
"$MAKE_BIN" -C "$CORE_BUILD_DIR" -j "$MAKE_JOBS" >"$CORE_BUILD_DIR/make.log" 2>&1
"$MAKE_BIN" -C "$CORE_BUILD_DIR" install >"$CORE_BUILD_DIR/install.log" 2>&1

verify_core
MANIFEST_TMP=$CORE_MANIFEST.tmp.$$
{
    printf 'lighttpd_version=%s\n' "$LIGHTTPD_VERSION"
    printf 'patch_sha256=%s\n' "$PATCH_SHA256"
    printf 'patched_source_dir=%s\n' "$PATCHED_SOURCE_DIR"
    printf 'core_build_dir=%s\n' "$CORE_BUILD_DIR"
    printf 'stage_root=%s\n' "$STAGE_ROOT"
    printf 'binary=%s\n' "$CORE_BIN"
    printf 'binary_sha256=%s\n' "$(sha256_file "$CORE_BIN")"
    printf 'plugin_hook_abi=3\n'
    printf 'openssl=%s\n' "$WITH_OPENSSL"
    printf 'response_hook_contract=entity_body_before_protocol_framing\n'
    printf 'strict_post_commit_action=http1_abort_connection_http2_stream_reset\n'
    printf 'response_content_encoding_scope=identity_only_until_evidenced\n'
} > "$MANIFEST_TMP"
mv "$MANIFEST_TMP" "$CORE_MANIFEST"

printf 'lighttpd_patched_core_build: PASS mode=build binary=%s patch_sha256=%s\n' \
    "$CORE_BIN" "$PATCH_SHA256"
