// SPDX-License-Identifier: Apache-2.0
//! Opt-in genuine-host test link arguments; authenticity is qualified by Root.
#![forbid(unsafe_code)]

use std::{
    collections::BTreeSet,
    env, fs,
    path::{Component, Path},
};

const ENVIRONMENT: &str = "LIGHTTPD_HOST_TEST_LINK_ARGS";
const AS_NEEDED: &str = "-Wl,--as-needed";
const EXPORT: &str = "-Wl,-export-dynamic";
const ARCHIVE: &str = "liblighttpd_rust_host_abi_aggregate.a";
const HOST_LIBS: &[&str] = &["-L/usr/lib/x86_64-linux-gnu", "-lpcre2-8", "-ldl"];

pub(crate) const HOST_OBJECT_NAMES: &[&str] = &[
    "server.c.o",
    "response.c.o",
    "connections.c.o",
    "h1.c.o",
    "sock_addr_cache.c.o",
    "fdevent_impl.c.o",
    "http_range.c.o",
    "network.c.o",
    "network_write.c.o",
    "data_config.c.o",
    "configfile.c.o",
    "configparser.c.o",
    "base64.c.o",
    "buffer.c.o",
    "burl.c.o",
    "log.c.o",
    "http_header.c.o",
    "http_kv.c.o",
    "http_status.c.o",
    "keyvalue.c.o",
    "chunk.c.o",
    "http_chunk.c.o",
    "fdevent.c.o",
    "fdevent_fdnode.c.o",
    "gw_backend.c.o",
    "stat_cache.c.o",
    "http_etag.c.o",
    "array.c.o",
    "algo_md5.c.o",
    "algo_sha1.c.o",
    "algo_splaytree.c.o",
    "configfile-glue.c.o",
    "http-header-glue.c.o",
    "http_cgi.c.o",
    "http_date.c.o",
    "plugin.c.o",
    "reqpool.c.o",
    "request.c.o",
    "sock_addr.c.o",
    "rand.c.o",
    "fdlog_maint.c.o",
    "fdlog.c.o",
    "sys-setjmp.c.o",
    "ck.c.o",
    "mod_rewrite.c.o",
    "mod_redirect.c.o",
    "mod_access.c.o",
    "mod_alias.c.o",
    "mod_indexfile.c.o",
    "mod_staticfile.c.o",
    "mod_setenv.c.o",
    "mod_expire.c.o",
    "mod_simple_vhost.c.o",
    "mod_evhost.c.o",
    "mod_fastcgi.c.o",
    "mod_scgi.c.o",
];

pub(crate) const RETENTION_NAMES: &[&str] = &[
    "__ltt_c_gw_authorizer_ok",
    "__ltt_c_gw_connection_close",
    "__ltt_c_gw_recv_response_error",
    "__ltt_c_h1_check_expect_100",
    "__ltt_c_h1_chunked",
    "__ltt_c_h1_read_body_unknown",
    "__ltt_c_http_chunk_append_buffer",
    "__ltt_c_http_chunk_append_file_fd",
    "__ltt_c_http_chunk_append_file_fd_range",
    "__ltt_c_http_chunk_append_file_ref",
    "__ltt_c_http_chunk_append_file_ref_range",
    "__ltt_c_http_chunk_append_mem",
    "__ltt_c_http_chunk_close",
    "__ltt_c_http_chunk_decode_append_trailers",
    "__ltt_c_http_chunk_transfer_cqlen",
    "__ltt_c_http_response_append_splice",
    "__ltt_c_http_response_body_clear",
    "__ltt_c_plugins_call_init",
    "__ltt_c_plugins_free",
    "__ltt_c_request_reset",
    "gw_recv_response",
    "h1_reqbody_read",
    "http_chunk_append_buffer",
    "http_chunk_append_file_fd",
    "http_chunk_append_file_fd_range",
    "http_chunk_append_file_ref",
    "http_chunk_append_file_ref_range",
    "http_chunk_append_mem",
    "http_chunk_close",
    "http_chunk_decode_append_buffer",
    "http_chunk_decode_append_data",
    "http_chunk_decode_append_mem",
    "http_chunk_decode_append_trailers",
    "http_chunk_msconnector_abort_response",
    "http_chunk_msconnector_entity_body",
    "http_chunk_msconnector_entity_close",
    "http_chunk_transfer_cqlen",
    "http_response_append_buffer",
    "http_response_append_mem",
    "http_response_append_splice",
    "http_response_body_clear",
    "http_response_prepare",
    "http_response_read",
    "msconnector_lighttpd_host_body_error",
    "msconnector_lighttpd_register_body_failure_owner",
    "msconnector_lighttpd_unregister_body_failure_owner",
    "plugins_call_handle_request_body",
    "plugins_call_handle_response_abort",
    "plugins_call_handle_response_body",
    "plugins_call_init",
    "plugins_free",
    "plugins_response_body_hook_registered",
    "request_reset",
];

fn normal_absolute(path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
}

fn file_operand(value: &str, expected: &str) -> bool {
    let path = Path::new(value);
    normal_absolute(path) && path.file_name().and_then(|name| name.to_str()) == Some(expected)
}

fn host_object_operand(value: &str, expected: &str) -> bool {
    let path = Path::new(value);
    normal_absolute(path)
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                name == expected
                    || matches!(
                        name.as_bytes(),
                        [first, second, b'-', rest @ ..]
                            if first.is_ascii_digit()
                                && second.is_ascii_digit()
                                && rest == expected.as_bytes()
                    )
            })
}

fn validate_args(args: &[String]) -> Result<(), String> {
    let mut cursor = 0;
    let mut prelude = BTreeSet::new();
    while let Some(value) = args.get(cursor) {
        if Path::new(value).is_absolute() {
            break;
        }
        let retention = value
            .strip_prefix("-Wl,--undefined=")
            .is_some_and(|name| RETENTION_NAMES.contains(&name));
        if value != AS_NEEDED && value != EXPORT && !retention {
            return Err("unadmitted host test link prelude".to_owned());
        }
        if !prelude.insert(value.as_str()) {
            return Err("duplicate host test link prelude".to_owned());
        }
        cursor += 1;
    }
    if !prelude.contains(AS_NEEDED) || !prelude.contains(EXPORT) {
        return Err("original host as-needed/export flags required".to_owned());
    }
    for expected in HOST_OBJECT_NAMES {
        let value = args.get(cursor).ok_or("missing genuine host object")?;
        if !host_object_operand(value, expected) {
            return Err(format!("expected absolute host object {expected}"));
        }
        cursor += 1;
    }
    let archive = args.get(cursor).ok_or("missing ordinary native archive")?;
    if !file_operand(archive, ARCHIVE) {
        return Err("one ordinary matching native archive required".to_owned());
    }
    cursor += 1;
    if args[cursor..]
        .iter()
        .map(String::as_str)
        .ne(HOST_LIBS.iter().copied())
    {
        return Err("exact original host library suffix required".to_owned());
    }
    Ok(())
}

pub(crate) fn parse_args(bytes: &[u8]) -> Result<Vec<String>, String> {
    if bytes.is_empty() || bytes.last() != Some(&0) {
        return Err("NUL-terminated host test link arguments required".to_owned());
    }
    let mut args = Vec::new();
    for entry in bytes[..bytes.len() - 1].split(|byte| *byte == 0) {
        if entry.is_empty() {
            return Err("empty host test link argument".to_owned());
        }
        let value = std::str::from_utf8(entry)
            .map_err(|_| "host test link argument is not UTF-8".to_owned())?;
        if value.contains('\n') || value.contains('\r') {
            return Err("line break in host test link argument".to_owned());
        }
        args.push(value.to_owned());
    }
    validate_args(&args)?;
    Ok(args)
}

pub(crate) fn emit() {
    println!("cargo:rerun-if-env-changed={ENVIRONMENT}");
    println!("cargo:rerun-if-changed=build-support/host-test-link.rs");
    let selected =
        env::var(ENVIRONMENT).expect("explicit LIGHTTPD_HOST_TEST_LINK_ARGS selection required");
    assert!(
        !selected.is_empty() && !selected.contains('\n') && !selected.contains('\r'),
        "valid host test link args filename required"
    );
    let path = Path::new(&selected);
    assert!(
        normal_absolute(path),
        "absolute selected link args file required"
    );
    println!("cargo:rerun-if-changed={selected}");
    let bytes = fs::read(path).expect("read selected host test link arguments");
    let args = parse_args(&bytes).expect("invalid selected host test link arguments");
    // All parsing finishes before any linker directive. Root separately binds
    // exact transformed object/archive bytes, same compiler/SDK and live owners.
    for value in args.iter().filter(|value| Path::new(value).is_absolute()) {
        let metadata = fs::metadata(value).expect("existing admitted native link input");
        assert!(
            metadata.is_file(),
            "regular admitted native link input required"
        );
        println!("cargo:rerun-if-changed={value}");
    }
    for value in args {
        println!("cargo:rustc-link-arg={value}");
    }
}
