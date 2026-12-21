// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

fn main() {
    println!("cargo:rerun-if-env-changed=MODSECURITY_LIB_DIR");
    if std::env::var_os("CARGO_FEATURE_NATIVE_ENGINE").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
    {
        if let Ok(directory) = std::env::var("MODSECURITY_LIB_DIR") {
            if !directory.is_empty() {
                // Link arguments on `modsecurity-rs` do not propagate to this binary.
                println!("cargo:rustc-link-arg-bin=engvoyext_proc=-Wl,-rpath,{directory}");
            }
        }
    }
}
