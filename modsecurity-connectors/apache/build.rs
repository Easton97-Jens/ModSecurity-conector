// SPDX-License-Identifier: Apache-2.0
//! Generate Apache/APR declarations from the explicitly selected APXS SDK.
#![forbid(unsafe_code)]

use std::{env, path::PathBuf, process::Command};

#[path = "../build-support/native-link.rs"]
mod native_link;

fn query(program: &str, arguments: &[&str]) -> String {
    let result = Command::new(program)
        .args(arguments)
        .output()
        .unwrap_or_else(|_| panic!("cannot execute selected Apache SDK tool {program}"));
    assert!(result.status.success(), "selected Apache SDK query failed");
    String::from_utf8(result.stdout)
        .expect("Apache SDK tool output must be UTF-8")
        .trim()
        .to_owned()
}

fn main() {
    native_link::main();
    for key in ["APACHE_APXS", "APACHE_INCLUDE_DIR", "APR_INCLUDE_DIR"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let apxs = env::var("APACHE_APXS").unwrap_or_else(|_| "apxs".into());
    let apache =
        env::var("APACHE_INCLUDE_DIR").unwrap_or_else(|_| query(&apxs, &["-q", "INCLUDEDIR"]));
    let apr = env::var("APR_INCLUDE_DIR").unwrap_or_else(|_| {
        let config = query(&apxs, &["-q", "APR_CONFIG"]);
        query(&config, &["--includedir"])
    });
    assert!(
        PathBuf::from(&apache).join("httpd.h").is_file(),
        "selected Apache headers missing"
    );
    assert!(
        PathBuf::from(&apr).join("apr.h").is_file(),
        "selected APR headers missing"
    );
    let declarations = r#"
#include <httpd.h>
#include <http_config.h>
#include <http_protocol.h>
#include <http_request.h>
#include <http_log.h>
#include <http_connection.h>
#include <mpm_common.h>
#include <ap_mpm.h>
#include <ap_release.h>
#include <ap_expr.h>
#include <util_filter.h>
#include <apr_buckets.h>
#include <apr_file_io.h>
#include <apr_strings.h>
#include <apr_date.h>
#include <apr_version.h>
"#;
    let bindings = bindgen::Builder::default()
        .header_contents("modsecurity_apache_sdk.h", declarations)
        .clang_arg(format!("-I{apache}"))
        .clang_arg(format!("-I{apr}"))
        .allowlist_type("(request_rec|conn_rec|server_rec|module|command_rec|cmd_parms|ap_filter_t|ap_expr_info_t|apr_.*)")
        .allowlist_function("(ap_(hook_.*|add_.*filter|remove_.*filter|register_.*filter|pass_brigade|get_brigade|setup_client_block|should_client_block|get_client_block|server_root_relative|runtime_dir_relative|check_cmd_context|die|log_error_|log_rerror_|mpm_query|get_server_banner|expr_parse_cmd_mi|expr_str_exec)|apr_(pool_cleanup_register|pool_cleanup_null|table_.*|pstrdup|brigade_.*|bucket_file_create|bucket_eos_create|file_mktemp|file_write_full|file_close|rfc822_date))")
        .allowlist_var("(AP_.*|APLOG_.*|APR_.*|HTTP_.*|OK|DECLINED|DONE|ACCESS_CONF|RSRC_CONF|NOT_IN_HTACCESS|MODULE_MAGIC_.*|REQUEST_.*|apr_bucket_type_.*|ap_bucket_type_(eor|error))")
        .derive_default(true)
        .generate_comments(false)
        .layout_tests(false)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("cannot generate bindings for selected Apache/APR SDK");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    bindings
        .write_to_file(out.join("apache.rs"))
        .expect("write Apache bindings");
    println!("cargo:rustc-env=APACHE_SELECTED_INCLUDE_DIR={apache}");
    println!("cargo:rustc-env=APR_SELECTED_INCLUDE_DIR={apr}");
}
