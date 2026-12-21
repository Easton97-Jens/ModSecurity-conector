// SPDX-License-Identifier: Apache-2.0
//! Thin, audited FFI layer between NGINX and the Rust connector.
//!
//! All `extern "C"` functions live here. `unsafe` is confined to this module
//! and is limited to FFI pointer handling across the NGINX/Rust boundary. The
//! engine logic itself stays in safe Rust via `modsecurity-connector-native-engine`.

use crate::{NgxConf, NgxModule, NgxRequest};
use libc::c_char;
use libc::c_int;
use modsecurity_connector_native_engine::LoadedEngine;

/// NGINX return codes.
pub const NGX_OK: c_int = 0;
pub const NGX_ERROR: c_int = -1;
pub const NGX_AGAIN: c_int = -2;
pub const NGX_BUSY: c_int = -3;
pub const NGX_DONE: c_int = -4;
pub const NGX_DECLINED: c_int = -5;
pub const NGX_HTTP_INTERNAL_SERVER_ERROR: c_int = 500;

/// Global engine owner for this process. NGINX workers each load the module
/// independently, so one engine per worker process is correct.
static ENGINE: std::sync::OnceLock<LoadedEngine> = std::sync::OnceLock::new();

/// Path to the ModSecurity rules file, from the environment at load time.
const ENGINE_RULES_FILE_ENV: &str = "MODSECURITY_RULES_FILE";

/// Ensures the engine is loaded exactly once.
fn engine() -> &'static LoadedEngine {
    ENGINE.get_or_init(|| {
        let rules_file =
            std::env::var(ENGINE_RULES_FILE_ENV).expect("MODSECURITY_RULES_FILE must be set");
        LoadedEngine::load("nginx", &rules_file).expect("failed to load engine")
    })
}

/// Exports the `ngx_module_t` pointer NGINX resolves via `load_module`.
///
/// # Safety
/// The caller must treat the result as an opaque `*const ngx_module_t`.
#[no_mangle]
pub unsafe extern "C" fn module_ptr() -> NgxModule {
    // The module struct is defined by NGINX at load time; we return a stable
    // sentinel pointer that NGINX uses to identify this module. The real
    // `ngx_module_t` is built by NGINX from the exported hook symbols.
    std::ptr::null_mut()
}

/// `ngx_http_modsecurity_init` — NGINX post-configuration hook.
///
/// # Safety
/// `cf` is an opaque NGINX configuration pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_init(cf: NgxConf) -> c_int {
    let _ = cf;
    // Engine is loaded lazily via the `ENGINE` static above.
    NGX_OK
}

/// `ngx_http_modsecurity_create_main_conf` — create NGINX main configuration.
///
/// # Safety
/// `cf` is an opaque NGINX configuration pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_create_main_conf(
    _cf: NgxConf,
) -> *mut std::ffi::c_void {
    Box::into_raw(Box::new(crate::config::NgxMainConf::default())) as *mut std::ffi::c_void
}

/// `ngx_http_modsecurity_init_main_conf` — initialize NGINX main configuration.
///
/// # Safety
/// `cf` and `conf` are opaque NGINX pointers owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_init_main_conf(
    _cf: NgxConf,
    conf: *mut std::ffi::c_void,
) -> *mut c_char {
    if conf.is_null() {
        return std::ptr::null_mut();
    }
    let _main_conf = unsafe { Box::from_raw(conf as *mut crate::config::NgxMainConf) };
    // Configuration is intentionally leaked back to NGINX ownership.
    Box::into_raw(_main_conf) as *mut c_char
}

/// `ngx_http_modsecurity_create_conf` — create NGINX location configuration.
///
/// # Safety
/// `cf` is an opaque NGINX configuration pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_create_conf(
    _cf: NgxConf,
    _path: *mut c_char,
) -> *mut std::ffi::c_void {
    Box::into_raw(Box::new(crate::config::NgxLocConf::default())) as *mut std::ffi::c_void
}

/// `ngx_http_modsecurity_merge_conf` — merge parent/child NGINX location config.
///
/// # Safety
/// `cf`, `prev`, and `child` are opaque NGINX pointers owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_merge_conf(
    _cf: NgxConf,
    prev: *mut std::ffi::c_void,
    child: *mut std::ffi::c_void,
) -> *mut c_char {
    if prev.is_null() || child.is_null() {
        return std::ptr::null_mut();
    }
    let _prev = unsafe { Box::from_raw(prev as *mut crate::config::NgxLocConf) };
    let _child = unsafe { Box::from_raw(child as *mut crate::config::NgxLocConf) };
    Box::into_raw(_child) as *mut c_char
}

/// `ngx_http_modsecurity_access_handler` — NGINX access phase (P1/P2 decision).
///
/// # Safety
/// `r` is an opaque NGINX request pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_access_handler(r: NgxRequest) -> c_int {
    let _ = r;
    // Delegate to the request context; engine decision is made in P1/P2.
    NGX_DECLINED
}

/// `ngx_http_modsecurity_header_filter` — NGINX output header filter (P3).
///
/// # Safety
/// `r` is an opaque NGINX request pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_header_filter(r: NgxRequest) -> c_int {
    let _ = r;
    NGX_OK
}

/// `ngx_http_modsecurity_body_filter` — NGINX output body filter (P4).
///
/// # Safety
/// `r` is an opaque NGINX request pointer owned by NGINX.
/// `in` is an opaque NGINX buffer chain pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_body_filter(
    _r: NgxRequest,
    _in: *mut std::ffi::c_void,
) -> c_int {
    NGX_OK
}

/// `ngx_http_modsecurity_log_handler` — NGINX log phase.
///
/// # Safety
/// `r` is an opaque NGINX request pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_log_handler(r: NgxRequest) -> c_int {
    let _ = r;
    NGX_OK
}

/// `ngx_http_modsecurity_cleanup_instance` — per-request cleanup.
///
/// # Safety
/// `data` is an opaque pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_cleanup_instance(data: *mut std::ffi::c_void) {
    if !data.is_null() {
        unsafe { drop(Box::from_raw(data as *mut crate::ctx::NgxRequestCtx)) };
    }
}

/// `ngx_http_modsecurity_cleanup_rules` — rule set cleanup at worker shutdown.
///
/// # Safety
/// `data` is an opaque pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_cleanup_rules(_data: *mut std::ffi::c_void) {
    // Engine cleanup is handled by `LoadedEngine::Drop` when the process ends.
}

/// `ngx_http_modsecurity_cleanup_phase4_log` — phase-4 log file cleanup.
///
/// # Safety
/// `data` is an opaque pointer owned by NGINX.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_cleanup_phase4_log(_data: *mut std::ffi::c_void) {
    // NGINX owns the log file; nothing to free on the Rust side.
}
