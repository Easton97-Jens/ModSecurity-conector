//! Build adapter for `modsecurity-rs`.
//!
//! Framework contract: the Framework provisions the libmodsecurity SDK and
//! exports `MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR`. This adapter
//! honors both variables. The hand-written FFI declares opaque types only, so
//! the include directory is consumed for provenance and upstream search, while
//! the library directory drives linking.
//!
//! With the `mock` backend selected (and `engine` disabled) no native library
//! is linked.

use std::env;
use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=MODSECURITY_LIB_DIR");
    println!("cargo:rerun-if-env-changed=MODSECURITY_INCLUDE_DIR");

    let engine = cfg!(feature = "engine");
    let mock = cfg!(feature = "mock");
    if engine && mock {
        panic!("features `engine` and `mock` are mutually exclusive");
    }
    if !engine {
        return;
    }

    // Framework contract variables. The include directory is recorded so that
    // builds carry the SDK provenance even though the FFI needs no headers.
    if let Ok(include_dir) = env::var("MODSECURITY_INCLUDE_DIR") {
        if !include_dir.is_empty() {
            println!("cargo:include-dir={}", include_dir);
        }
    }

    let lib_dir = env::var("MODSECURITY_LIB_DIR")
        .ok()
        .filter(|v| !v.is_empty());
    if let Some(dir) = &lib_dir {
        println!("cargo:rustc-link-search=native={}", dir);
    }

    if try_pkg_config() {
        return;
    }

    println!("cargo:rustc-link-lib=dylib=modsecurity");
    if lib_dir.is_none() {
        for dir in system_library_dirs() {
            println!("cargo:rustc-link-search=native={}", dir);
        }
    }
}

/// Probe pkg-config for libmodsecurity and translate its output into link
/// directives. Returns `true` when pkg-config resolved the library.
fn try_pkg_config() -> bool {
    let Ok(output) = Command::new("pkg-config")
        .args(["--libs", "libmodsecurity"])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let flags = String::from_utf8_lossy(&output.stdout);
    let mut linked = false;
    for flag in flags.split_whitespace() {
        if let Some(path) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={}", path);
        } else if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib=dylib={}", lib);
            linked = true;
        }
    }
    linked
}

fn system_library_dirs() -> Vec<&'static str> {
    [
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/lib64",
        "/usr/lib",
        "/usr/local/lib",
    ]
    .into_iter()
    .filter(|dir| Path::new(dir).is_dir())
    .collect()
}
