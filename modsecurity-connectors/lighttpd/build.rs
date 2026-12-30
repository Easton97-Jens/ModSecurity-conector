// SPDX-License-Identifier: Apache-2.0
//! Generate the patched plugin ABI from the explicitly selected host build.
#![forbid(unsafe_code)]

#[path = "../build-support/native-link.rs"]
mod native_link;

#[cfg(feature = "native-patched")]
fn native_patched() {
    use std::{env, fs, path::PathBuf};

    assert_eq!(
        env::var("CARGO_CFG_TARGET_OS").as_deref(),
        Ok("linux"),
        "the selected patched lighttpd integration currently requires Linux"
    );
    assert_eq!(
        env::var("HOST"),
        env::var("TARGET"),
        "select a native lighttpd SDK; cross-build ABI evidence is unavailable"
    );
    let source = PathBuf::from(
        env::var_os("LIGHTTPD_NATIVE_SOURCE_DIR").expect("select LIGHTTPD_NATIVE_SOURCE_DIR"),
    )
    .canonicalize()
    .expect("selected patched lighttpd source directory");
    let build = PathBuf::from(
        env::var_os("LIGHTTPD_NATIVE_BUILD_DIR").expect("select LIGHTTPD_NATIVE_BUILD_DIR"),
    )
    .canonicalize()
    .expect("selected patched lighttpd build directory");
    assert!(source.join("src/plugin.h").is_file(), "missing plugin SDK");
    assert!(
        build.join("config.h").is_file(),
        "missing generated host configuration"
    );
    let declarations = r#"
#include "first.h"
#include "base.h"
#include "plugin.h"
#include "chunk.h"
#include "http_chunk.h"
#include "http_header.h"
#include "http_kv.h"
#include "http_status.h"
#include "fdevent.h"
#include "request.h"
#include "response.h"
#include "sock_addr.h"
#if !defined(LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION)
#error "a stock lighttpd SDK cannot build the patched native plugin"
#elif LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION != 2
#error "unsupported patched lighttpd stream hook ABI"
#endif
enum { MSCONNECTOR_SELECTED_PLUGIN_VERSION = LIGHTTPD_VERSION_ID };
enum { MSCONNECTOR_SELECTED_REQUEST_STREAM_FLAGS =
    FDEVENT_STREAM_REQUEST | FDEVENT_STREAM_REQUEST_BUFMIN };
"#;
    let bindings = bindgen::Builder::default()
        .header_contents("modsecurity_lighttpd_sdk.h", declarations)
        .clang_arg("-DHAVE_CONFIG_H")
        .clang_arg(format!("-I{}", build.display()))
        .clang_arg(format!("-I{}", source.join("src").display()))
        .allowlist_type("(plugin.*|config_.*|request_st|server|connection|buffer|array|data_.*|chunk.*|sock_addr|handler_t|http_.*)")
        .allowlist_function("(config_plugin_values_init|config_check_cond|http_method_buf|http_version_buf|sock_addr_get_port|http_header_(request_get|response_.*)|http_response_reset|http_status_set_err.*|http_chunk_.*|chunkqueue_.*|chunk_file_pread|buffer_.*|log_error)")
        .allowlist_var("(LIGHTTPD_.*|MSCONNECTOR_SELECTED_.*|HANDLER_.*|PLUGIN_.*|T_CONFIG_.*|TYPE_.*|MEM_CHUNK|FILE_CHUNK|HTTP_.*|FDEVENT_.*|CON_STATE_.*)")
        .derive_default(true)
        .wrap_unsafe_ops(true)
        .generate_comments(false)
        .layout_tests(true)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("cannot generate selected patched lighttpd ABI");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    bindings
        .write_to_file(out.join("lighttpd.rs"))
        .expect("write patched lighttpd bindings");
    let configuration = fs::read_to_string(build.join("config.h"))
        .expect("read selected generated host configuration");
    let version = configuration
        .lines()
        .find_map(|line| line.strip_prefix("#define PACKAGE_VERSION "))
        .expect("selected host version")
        .trim_matches('"');
    println!("cargo:rustc-env=LIGHTTPD_NATIVE_SELECTED_VERSION={version}");
}

fn main() {
    native_link::main();
    for key in ["LIGHTTPD_NATIVE_SOURCE_DIR", "LIGHTTPD_NATIVE_BUILD_DIR"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    #[cfg(feature = "native-patched")]
    native_patched();
}
