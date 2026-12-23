// SPDX-License-Identifier: Apache-2.0
//! Final-artifact linking shared by all connector packages.
#![forbid(unsafe_code)]

pub fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    // Native SDK metadata also crosses the canonical application into thin binaries.
    let paths = std::env::var_os("DEP_MSCONNECTOR_NATIVE_ENGINE_RUNTIME_PATHS")
        .or_else(|| std::env::var_os("DEP_MSCONNECTOR_ENVOY_APPLICATION_RUNTIME_PATHS"))
        .or_else(|| std::env::var_os("DEP_MODSECURITY_RUNTIME_PATHS"));
    if let Some(paths) = paths {
        if std::env::var("CARGO_PKG_NAME").as_deref() == Ok("modsecurity-connector-envoy-ext-proc")
        {
            println!("cargo::metadata=runtime_paths={}", paths.to_string_lossy());
        }
        for directory in std::env::split_paths(&paths) {
            if !directory.as_os_str().is_empty() {
                println!("cargo:rustc-link-arg=-Wl,-rpath,{}", directory.display());
            }
        }
    }
}
