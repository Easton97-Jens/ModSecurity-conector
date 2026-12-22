// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

fn main() {
    // Forward the FFI's resolved SDK selection through this library crate.
    // `rustc-link-arg` itself is not inherited by connector executables/DSOs.
    if let Some(paths) = std::env::var_os("DEP_MODSECURITY_RUNTIME_PATHS") {
        println!("cargo::metadata=runtime_paths={}", paths.to_string_lossy());
        // This package's integration tests are final artifacts too.
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
            for directory in std::env::split_paths(&paths) {
                if !directory.as_os_str().is_empty() {
                    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", directory.display());
                }
            }
        }
    }
}
