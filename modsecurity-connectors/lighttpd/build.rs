// SPDX-License-Identifier: Apache-2.0
//! Generate the patched plugin ABI from the explicitly selected host build.
#![forbid(unsafe_code)]

#[cfg(feature = "native-rust-host-test-link")]
#[path = "build-support/host-test-link.rs"]
mod host_test_link;

#[path = "../build-support/native-link.rs"]
mod native_link;

#[cfg(all(feature = "native-patched", not(feature = "native-rust-host-abi2")))]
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

#[cfg(feature = "native-rust-host-abi2")]
fn native_rust_host_abi2() {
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
    let source =
        PathBuf::from(env::var_os("LIGHTTPD_HOST_SOURCE").expect("select LIGHTTPD_HOST_SOURCE"))
            .canonicalize()
            .expect("selected patched lighttpd source directory");
    let build =
        PathBuf::from(env::var_os("LIGHTTPD_HOST_BUILD").expect("select LIGHTTPD_HOST_BUILD"))
            .canonicalize()
            .expect("selected patched lighttpd build directory");
    assert!(source.join("src/plugin.h").is_file(), "missing plugin SDK");
    assert!(
        build.join("config.h").is_file(),
        "missing generated host configuration"
    );
    assert_eq!(
        env::var("CARGO_CFG_TARGET_ARCH").as_deref(),
        Ok("x86_64"),
        "the selected Rust host ABI requires x86_64"
    );
    assert!(
        !env::vars_os().any(|(name, _)| name
            .to_string_lossy()
            .starts_with("BINDGEN_EXTRA_CLANG_ARGS")),
        "use only the explicitly admitted LIGHTTPD_HOST_CLANG_ARGS file"
    );
    let extra_path = PathBuf::from(
        env::var_os("LIGHTTPD_HOST_CLANG_ARGS").expect("admitted NUL-separated clang arguments"),
    );
    let extra = fs::read(&extra_path).expect("read admitted ABI clang arguments");
    let extra: Vec<String> = extra
        .split(|byte| *byte == 0)
        .filter(|value| !value.is_empty())
        .map(|value| String::from_utf8(value.to_vec()).expect("UTF-8 admitted ABI argument"))
        .collect();
    let mut args = vec![
        "-x".to_owned(),
        "c".to_owned(),
        "-std=gnu11".to_owned(),
        "-DHAVE_CONFIG_H".to_owned(),
        format!("-I{}", build.display()),
        format!("-I{}", source.join("src").display()),
    ];
    args.extend(extra);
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
        .clang_args(&args)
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
    for key in [
        "LIGHTTPD_HOST_SOURCE",
        "LIGHTTPD_HOST_BUILD",
        "LIGHTTPD_HOST_CLANG_ARGS",
        "LIGHTTPD_HOST_LIBCLANG_FILE",
        "LIBCLANG_PATH",
        "BINDGEN_EXTRA_CLANG_ARGS",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    println!("cargo:rerun-if-changed={}", extra_path.display());
}

fn main() {
    native_link::main();
    for key in ["LIGHTTPD_NATIVE_SOURCE_DIR", "LIGHTTPD_NATIVE_BUILD_DIR"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    #[cfg(all(feature = "native-patched", not(feature = "native-rust-host-abi2")))]
    native_patched();
    #[cfg(feature = "native-rust-host-abi2")]
    native_rust_host_abi2();
    #[cfg(feature = "native-rust-host-test-link")]
    host_test_link::emit();
}
