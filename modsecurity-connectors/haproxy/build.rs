// SPDX-License-Identifier: Apache-2.0
//! Generate the native filter ABI from the selected HAProxy build's headers.
#![forbid(unsafe_code)]

#[path = "../build-support/native-link.rs"]
mod native_link;

#[cfg(feature = "native-htx")]
fn native_htx() {
    use std::{env, fs, path::PathBuf};

    let source = PathBuf::from(
        env::var_os("HAPROXY_HTX_SOURCE_DIR").expect("select HAPROXY_HTX_SOURCE_DIR"),
    )
    .canonicalize()
    .expect("selected HAProxy source directory");
    let arguments = PathBuf::from(
        env::var_os("HAPROXY_HTX_CLANG_ARGS").expect("select HAPROXY_HTX_CLANG_ARGS"),
    );
    let version = fs::read_to_string(source.join("VERSION")).expect("HAProxy VERSION");
    let flags = fs::read_to_string(&arguments).expect("selected HAProxy ABI arguments");
    let flags: Vec<_> = flags.lines().filter(|arg| !arg.is_empty()).collect();
    assert!(
        flags.contains(&format!("-I{}", source.join("include").display()).as_str()),
        "ABI arguments must include the selected source's headers"
    );
    let headers = r#"
#include <haproxy/api.h>
#include <haproxy/filters.h>
#include <haproxy/vars.h>
#include <haproxy/http_ana.h>
#include <haproxy/htx.h>
#include <haproxy/stream.h>
#include <haproxy/stconn.h>
#include <haproxy/global-t.h>
#include <haproxy/tools.h>
#include <haproxy/session.h>
#include <haproxy/connection.h>
"#;
    let bindings = bindgen::Builder::default()
        .header_contents("modsecurity_haproxy_sdk.h", headers)
        .clang_args(flags)
        .allowlist_type("(stream|filter|flt_.*|proxy|http_msg|htx.*|buffer|sample|redirect_rule|sc_flags)")
        .allowlist_function("(flt_register_keywords|vars_get_by_name|http_reply_and_close|http_error_message|http_set_term_flags|http_apply_redirect_rule|stream_abort|stream_shutdown_self|addr_to_str)")
        .allowlist_var("(FLT_.*|CF_.*|HTX_.*|SMP_.*|SF_.*|SC_.*|CO_.*|PROTO_.*|OBJ_.*|AF_.*|REDIRECT_.*|global)")
        .derive_default(true)
        .wrap_unsafe_ops(true)
        .generate_comments(false)
        .layout_tests(false)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("cannot generate selected HAProxy native ABI");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    bindings
        .write_to_file(out.join("haproxy.rs"))
        .expect("write HAProxy native bindings");
    println!("cargo:rerun-if-changed={}", arguments.display());
    println!(
        "cargo:rerun-if-changed={}",
        source.join("VERSION").display()
    );
    println!(
        "cargo:rustc-env=HAPROXY_SELECTED_VERSION={}",
        version.trim()
    );
}

fn main() {
    native_link::main();
    for key in ["HAPROXY_HTX_SOURCE_DIR", "HAPROXY_HTX_CLANG_ARGS"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    #[cfg(feature = "native-htx")]
    native_htx();
}
