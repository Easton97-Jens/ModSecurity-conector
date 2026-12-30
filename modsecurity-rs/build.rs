// SPDX-License-Identifier: Apache-2.0
//! Build adapter for `modsecurity-rs`.
//!
//! Framework contract: the Framework provisions the libModSecurity SDK and
//! exports `MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR`. This adapter
//! honors both variables, then tries `pkg-config`, then the system
//! directories.
//!
//! Version gate: the FFI is written against libModSecurity v3.0.18 (it uses
//! the v3.0.18 rules-messages API). The adapter reads
//! `MODSECURITY_VERSION_NUM` from the `modsecurity/modsecurity.h` it finds
//! and refuses older versions with a message that names the header it read.
//!
//! When `MODSECURITY_LIB_DIR` is set, the adapter also records it as the
//! runtime search path (`-Wl,-rpath`), so the binaries load the library they
//! were linked against instead of an older system copy.
//!
//! With the `mock` backend selected (and `engine` disabled) no native library
//! is linked and no version is checked.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `MODSECURITY_VERSION_NUM` of libModSecurity v3.0.18.
const MINIMUM_VERSION_NUM: u64 = 30_180_100;
const MINIMUM_VERSION: &str = "3.0.18";

fn main() {
    for var in [
        "MODSECURITY_LIB_DIR",
        "MODSECURITY_INCLUDE_DIR",
        "PKG_CONFIG_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }

    let engine = cfg!(feature = "engine");
    let mock = cfg!(feature = "mock");
    assert!(
        !(engine && mock),
        "backend features `engine` and `mock` are mutually exclusive"
    );
    if !engine {
        // The mock backend is selected explicitly in a separate build.
        return;
    }

    let include_dir = non_empty_env("MODSECURITY_INCLUDE_DIR");
    let lib_dir = non_empty_env("MODSECURITY_LIB_DIR");

    check_version(include_dir.as_deref());

    if let Some(dir) = &lib_dir {
        let library = Path::new(dir).join("libmodsecurity.so");
        if !library.exists() {
            panic!(
                "MODSECURITY_LIB_DIR={dir} does not contain libmodsecurity.so; \
                 point it at the lib directory of a libModSecurity >= {MINIMUM_VERSION} build"
            );
        }
        println!("cargo:rustc-link-search=native={dir}");
        println!("cargo:rustc-link-lib=dylib=modsecurity");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{dir}");
        export_runtime_paths(&[PathBuf::from(dir)]);
        return;
    }

    if try_pkg_config_libs() {
        return;
    }

    println!("cargo:rustc-link-lib=dylib=modsecurity");
    for dir in system_library_dirs() {
        println!("cargo:rustc-link-search=native={dir}");
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// Find `modsecurity/modsecurity.h` and refuse versions below the minimum.
fn check_version(include_dir: Option<&str>) {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = include_dir {
        candidates.push(PathBuf::from(dir));
    } else {
        candidates.extend(pkg_config_include_dirs());
        candidates.push(PathBuf::from("/usr/local/include"));
        candidates.push(PathBuf::from("/usr/include"));
    }

    let header = candidates
        .iter()
        .map(|dir| dir.join("modsecurity").join("modsecurity.h"))
        .find(|path| path.is_file());
    let Some(header) = header else {
        panic!(
            "libModSecurity headers not found (looked in {candidates:?}); set \
             MODSECURITY_INCLUDE_DIR and MODSECURITY_LIB_DIR to a libModSecurity >= \
             {MINIMUM_VERSION} build"
        );
    };
    println!("cargo:rerun-if-changed={}", header.display());

    let text = fs::read_to_string(&header)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", header.display()));
    let version = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("#define MODSECURITY_VERSION_NUM"))
        .find_map(|rest| rest.trim().parse::<u64>().ok())
        .unwrap_or_else(|| {
            panic!(
                "{} does not define MODSECURITY_VERSION_NUM",
                header.display()
            )
        });
    if version < MINIMUM_VERSION_NUM {
        panic!(
            "{} declares MODSECURITY_VERSION_NUM {version}; modsecurity-rs requires \
             libModSecurity >= {MINIMUM_VERSION} ({MINIMUM_VERSION_NUM}). Set \
             MODSECURITY_INCLUDE_DIR and MODSECURITY_LIB_DIR to a newer build.",
            header.display()
        );
    }
}

fn pkg_config(args: &[&str]) -> Option<String> {
    let output = Command::new("pkg-config").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn pkg_config_include_dirs() -> Vec<PathBuf> {
    pkg_config(&["--cflags-only-I", "modsecurity"])
        .or_else(|| pkg_config(&["--cflags-only-I", "libmodsecurity"]))
        .map(|flags| {
            flags
                .split_whitespace()
                .filter_map(|flag| flag.strip_prefix("-I"))
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Translate `pkg-config --libs` into link directives (with an rpath for
/// every `-L` directory). Returns `true` when pkg-config resolved the
/// library.
fn try_pkg_config_libs() -> bool {
    let Some(flags) = pkg_config(&["--libs", "modsecurity"])
        .or_else(|| pkg_config(&["--libs", "libmodsecurity"]))
    else {
        return false;
    };
    let mut linked = false;
    let mut runtime_paths = Vec::new();
    for flag in flags.split_whitespace() {
        if let Some(path) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
            println!("cargo:rustc-link-arg=-Wl,-rpath,{path}");
            runtime_paths.push(PathBuf::from(path));
        } else if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib=dylib={lib}");
            linked = true;
        }
    }
    if linked {
        export_runtime_paths(&runtime_paths);
    }
    linked
}

/// Native link arguments apply only to this package's final artifacts.
/// Expose the selected SDK paths to immediate dependents via `links` metadata;
/// connector build scripts must emit their own final-artifact link arguments.
fn export_runtime_paths(paths: &[PathBuf]) {
    let joined = env::join_paths(paths).expect("SDK runtime paths must be representable");
    println!("cargo::metadata=runtime_paths={}", joined.to_string_lossy());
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
