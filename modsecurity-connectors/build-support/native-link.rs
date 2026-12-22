// SPDX-License-Identifier: Apache-2.0
//! Final-artifact linking shared by all connector packages.
#![forbid(unsafe_code)]

pub fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    // Prefer the common engine bridge. A direct FFI consumer (ext_authz)
    // receives the same metadata directly from modsecurity-rs.
    let paths = std::env::var_os("DEP_MSCONNECTOR_NATIVE_ENGINE_RUNTIME_PATHS")
        .or_else(|| std::env::var_os("DEP_MODSECURITY_RUNTIME_PATHS"));
    if let Some(paths) = paths {
        for directory in std::env::split_paths(&paths) {
            if !directory.as_os_str().is_empty() {
                println!("cargo:rustc-link-arg=-Wl,-rpath,{}", directory.display());
            }
        }
    }
}
