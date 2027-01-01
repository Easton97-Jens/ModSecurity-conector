//! Generate bindgen bindings and layout assertions for the selected ABI-2 SDK.
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(feature = "native-abi2")]
#[path = "tools/layout_probe.rs"]
mod layout_probe;
#[cfg(feature = "native-abi2")]
fn native() {
    use std::{env, fs, path::PathBuf};
    assert_eq!(
        env::var("HOST").unwrap(),
        env::var("TARGET").unwrap(),
        "no cross-SDK claim"
    );
    assert_eq!(env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("linux"));
    assert_eq!(env::var("CARGO_CFG_TARGET_ARCH").as_deref(), Ok("x86_64"));
    assert!(
        env::var_os("BINDGEN_EXTRA_CLANG_ARGS").is_none(),
        "use the explicitly admitted argument file"
    );
    let source =
        PathBuf::from(env::var_os("LIGHTTPD_HOST_SOURCE").expect("real declared-ABI2 SDK source"))
            .canonicalize()
            .unwrap();
    let build =
        PathBuf::from(env::var_os("LIGHTTPD_HOST_BUILD").expect("real generated SDK config"))
            .canonicalize()
            .unwrap();
    for name in [
        "request.h",
        "plugin.h",
        "plugins.h",
        "http_chunk.h",
        "chunk.h",
        "stat_cache.h",
        "gw_backend.h",
    ] {
        assert!(
            source.join("src").join(name).is_file(),
            "missing actual SDK header {name}"
        );
    }
    let config = fs::read_to_string(build.join("config.h")).expect("generated config.h");
    assert!(
        config
            .lines()
            .any(|line| line.trim() == "#define PACKAGE_VERSION \"1.4.85\""),
        "wrong selected external release"
    );
    let extra_path = PathBuf::from(
        env::var_os("LIGHTTPD_HOST_CLANG_ARGS").expect("admitted NUL-separated clang arguments"),
    );
    let extra = fs::read(&extra_path).unwrap();
    let extra: Vec<String> = extra
        .split(|b| *b == 0)
        .filter(|v| !v.is_empty())
        .map(|v| String::from_utf8(v.to_vec()).unwrap())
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
    let wrapper =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("bindgen/wrapper.h");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let bindings=bindgen::Builder::default().header(wrapper.to_string_lossy()).clang_args(&args)
  .allowlist_type("(plugin.*|request.*|server|connection|buffer|array|data_.*|chunk.*|stat.*|response_dechunk|gw_.*|fdnode.*|handler_t|http_.*|unix_time64_t|off_t|msconnector_.*)")
  .allowlist_function("(__ltt_c_.*|chunk.*|buffer_.*|http_.*|plugins_.*|request_reset|h1_reqbody_read|gw_recv_response|msconnector_.*|fdevent_(fdnode_event_clr|ioctl_fionread)|log_(error|perror))")
  .allowlist_var("(LIGHTTPD_.*|MSCONNECTOR_.*|HANDLER_.*|PLUGIN_.*|MEM_CHUNK|FILE_CHUNK|HTTP_.*|FDEVENT_.*|CON_STATE_.*|BACKEND_.*|GW_AUTHORIZER|EAGAIN|EINTR)")
  .derive_default(true).wrap_unsafe_ops(true).generate_comments(false).layout_tests(true)
  .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
  .generate().expect("genuine declared SDK bindgen failed");
    bindings.write_to_file(out.join("lighttpd.rs")).unwrap();
    layout_probe::generate(&wrapper, &args, &out).expect("actual C/Rust layout extraction failed");
    for name in [
        "LIGHTTPD_HOST_SOURCE",
        "LIGHTTPD_HOST_BUILD",
        "LIGHTTPD_HOST_CLANG_ARGS",
        "LIGHTTPD_HOST_LIBCLANG_FILE",
        "LIBCLANG_PATH",
        "BINDGEN_EXTRA_CLANG_ARGS",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed={}", extra_path.display());
    println!("cargo:rerun-if-changed={}", wrapper.display());
}
fn main() {
    #[cfg(feature = "native-abi2")]
    native();
}
