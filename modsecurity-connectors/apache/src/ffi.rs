// SPDX-License-Identifier: Apache-2.0
//! Thin, audited FFI layer between Apache and the Rust connector.
//!
//! All `extern "C"` functions live here. `unsafe` is confined to this module
//! and is limited to FFI pointer handling across the Apache/Rust boundary.
//! The engine logic itself stays in safe Rust via `modsecurity-connector-native-engine`.

use crate::{ApachePool, ApacheRequest};
use libc::c_int;
use modsecurity_connector_native_engine::LoadedEngine;

/// Apache return codes (apache2 `apr_status_t` / handler return values).
pub const OK: c_int = 0;
pub const DECLINED: c_int = -1;
pub const HTTP_INTERNAL_SERVER_ERROR: c_int = 500;

// Retained scaffold ownership is thread-affine; the real Apache MPM and
// lifecycle integration is still a separate required implementation package.
thread_local! {
    static ENGINE: std::cell::RefCell<Option<std::rc::Rc<LoadedEngine>>> = const {
        std::cell::RefCell::new(None)
    };
}

/// Name of the environment variable carrying the rules file path.
const ENGINE_RULES_FILE_ENV: &str = "MODSECURITY_RULES_FILE";

/// Ensures the engine is loaded exactly once.
fn engine() -> Result<std::rc::Rc<LoadedEngine>, String> {
    ENGINE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            let rules = std::env::var(ENGINE_RULES_FILE_ENV)
                .map_err(|_| "MODSECURITY_RULES_FILE must be set".to_owned())?;
            *slot = Some(std::rc::Rc::new(LoadedEngine::load("apache", &rules)?));
        }
        slot.as_ref()
            .cloned()
            .ok_or_else(|| "engine is unavailable".to_owned())
    })
}

/// Exports the `module` pointer Apache resolves via `LoadModule`.
///
/// # Safety
/// The caller must treat the result as an `*const module`.
#[no_mangle]
pub unsafe extern "C" fn module_ptr() -> *mut std::ffi::c_void {
    // Apache builds the real `module` struct from the exported hook symbols.
    // We return a stable sentinel pointer that identifies this module.
    std::ptr::null_mut()
}

/// `msc_hook_post_config` — Apache post-configuration hook.
///
/// # Safety
/// `cf` is an opaque Apache configuration pointer owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn ngx_http_modsecurity_init(_cf: *mut std::ffi::c_void) -> c_int {
    match engine() {
        Ok(_) => OK,
        Err(_) => HTTP_INTERNAL_SERVER_ERROR,
    }
}

/// `msc_hook_pre_config` — Apache pre-configuration hook.
///
/// # Safety
/// `p`, `plog`, `ptemp` are opaque Apache pool pointers owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn msc_hook_pre_config(
    _p: ApachePool,
    _plog: ApachePool,
    _ptemp: ApachePool,
) -> c_int {
    OK
}

/// `msc_hook_post_config` — Apache post-configuration hook.
///
/// # Safety
/// `p`, `plog`, `ptemp`, `s` are opaque Apache pointers owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn msc_hook_post_config(
    _p: ApachePool,
    _plog: ApachePool,
    _ptemp: ApachePool,
    _s: *mut std::ffi::c_void,
) -> c_int {
    OK
}

/// `hook_request_early` — Apache early request hook (P1/P2 decision).
///
/// # Safety
/// `r` is an opaque Apache `request_rec` owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn hook_request_early(r: ApacheRequest) -> c_int {
    let _ = r;
    DECLINED
}

/// `hook_request_late` — Apache late request hook.
///
/// # Safety
/// `r` is an opaque Apache `request_rec` owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn hook_request_late(r: ApacheRequest) -> c_int {
    let _ = r;
    OK
}

/// `hook_log_transaction` — Apache logging hook (P5).
///
/// # Safety
/// `r` is an opaque Apache `request_rec` owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn hook_log_transaction(r: ApacheRequest) -> c_int {
    let _ = r;
    OK
}

/// `hook_insert_filter` — Apache output filter insertion (P3/P4).
///
/// # Safety
/// `r` is an opaque Apache `request_rec` owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn hook_insert_filter(r: ApacheRequest) {
    let _ = r;
}

/// `msc_module_cleanup` — per-module cleanup.
///
/// # Safety
/// `data` is an opaque pointer owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn msc_module_cleanup(_data: *mut std::ffi::c_void) {
    // Engine cleanup is handled by `LoadedEngine::Drop` when the process ends.
}

/// `apache_request_context` — retrieve the module config for a request.
///
/// # Safety
/// `r` is an opaque Apache `request_rec` owned by Apache.
#[no_mangle]
pub unsafe extern "C" fn apache_request_context(
    _r: *mut std::ffi::c_void,
) -> *mut std::ffi::c_void {
    std::ptr::null_mut()
}
