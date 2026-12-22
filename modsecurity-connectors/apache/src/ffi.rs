// SPDX-License-Identifier: Apache-2.0
//! Apache-owned pointers are borrowed only in their live callback. Native
//! transactions remain on their Prefork owner thread and one APR cleanup owns
//! each Rust allocation. No Rust borrow crosses a reentrant filter invocation.

use crate::{
    config::{RuleSource, ServerPolicy},
    ctx::native::NativeRequest,
};
use modsecurity_connector_native_engine::{NativeOps, NativeOpsWeak};
use modsecurity_core::{
    decision::{self, OwnedDecision},
    error::{Error, ErrorCode},
    runtime::connector_runtime::{HostAction, Runtime},
    transaction_contract::{Profile, PHASE_MASK_ALL},
};
use std::{
    cell::{Cell, RefCell},
    ffi::{c_char, c_int, c_void},
    panic::{catch_unwind, AssertUnwindSafe},
    ptr,
    rc::Rc,
};

#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::all
)]
mod sys {
    include!(concat!(env!("OUT_DIR"), "/apache.rs"));
}
use sys::*;

mod request;
mod response;
mod settings;

const PROFILE: Profile<'static> = Profile {
    profile_id: 1,
    profile_name: Some("apache"),
    connector_id: Some("apache"),
    host_adapter_id: Some("native-httpd-module"),
    direct_phase_mask: PHASE_MASK_ALL,
    companion_phase_mask: 0,
    strict_post_commit_action: 1,
    private_default_binding: 0,
};
const INPUT_FILTER: &std::ffi::CStr = c"MODSECURITY_RUST_REPLAY";
const OUTPUT_FILTER: &std::ffi::CStr = c"MODSECURITY_RUST_OUT";

#[derive(Default)]
struct ServerConf {
    policy: ServerPolicy,
    runtime: Option<Rc<Runtime<NativeOps>>>,
}

thread_local! {
    static RELOAD_ENGINE: RefCell<Option<NativeOpsWeak>> = const { RefCell::new(None) };
    static NEXT_REQUEST: Cell<u64> = const { Cell::new(0) };
}

/// Real data descriptor consumed by mod_so, using the selected SDK's MMN.
#[used]
#[no_mangle]
#[allow(non_upper_case_globals)] // Apache's required LoadModule ABI name.
pub static mut security3_module: module = module {
    version: MODULE_MAGIC_NUMBER_MAJOR as _,
    minor_version: MODULE_MAGIC_NUMBER_MINOR as _,
    module_index: -1,
    // Keep Apache's historical IfModule identifier; this is a loader/config
    // identity, not a claim that the implementation is compiled from C.
    name: c"mod_security3.c".as_ptr(),
    dynamic_load_handle: ptr::null_mut(),
    next: ptr::null_mut(),
    magic: MODULE_MAGIC_COOKIE as _,
    rewrite_args: None,
    create_dir_config: None,
    merge_dir_config: None,
    create_server_config: Some(settings::create_server),
    merge_server_config: Some(settings::merge_server),
    cmds: &raw const settings::COMMANDS as _,
    register_hooks: Some(register_hooks),
    flags: AP_MODULE_FLAG_NONE as _,
};

unsafe extern "C" fn register_hooks(_pool: *mut apr_pool_t) {
    unsafe {
        ap_hook_post_config(
            Some(post_config),
            ptr::null(),
            ptr::null(),
            APR_HOOK_REALLY_LAST as _,
        );
        ap_hook_fixups(
            Some(request::late),
            ptr::null(),
            ptr::null(),
            APR_HOOK_REALLY_FIRST,
        );
        ap_hook_log_transaction(
            Some(request::log_transaction),
            ptr::null(),
            ptr::null(),
            APR_HOOK_LAST as _,
        );
        ap_hook_insert_filter(
            Some(response::insert),
            ptr::null(),
            ptr::null(),
            APR_HOOK_LAST as _,
        );
        ap_register_input_filter(
            INPUT_FILTER.as_ptr(),
            Some(request::replay),
            None,
            ap_filter_type_AP_FTYPE_RESOURCE,
        );
        ap_register_output_filter(
            OUTPUT_FILTER.as_ptr(),
            Some(response::output),
            None,
            ap_filter_type_AP_FTYPE_CONTENT_SET - 3,
        );
    }
}

unsafe fn module_index() -> Option<usize> {
    usize::try_from(unsafe { (*ptr::addr_of!(security3_module)).module_index }).ok()
}

unsafe fn server_conf(server: *mut server_rec) -> *mut ServerConf {
    let Some(index) = (unsafe { module_index() }) else {
        return ptr::null_mut();
    };
    if server.is_null() || unsafe { (*server).module_config.is_null() } {
        return ptr::null_mut();
    }
    unsafe { *(*server).module_config.cast::<*mut c_void>().add(index) }.cast()
}

unsafe extern "C" fn drop_box<T>(data: *mut c_void) -> apr_status_t {
    if !data.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
            drop(Box::from_raw(data.cast::<T>()))
        }));
    }
    0
}

unsafe fn pool_box<T>(pool: *mut apr_pool_t, value: T) -> *mut T {
    if pool.is_null() {
        return ptr::null_mut();
    }
    let owned = Box::into_raw(Box::new(value));
    // SAFETY: APR owns one cleanup record; consumers only store borrowed slots.
    unsafe {
        apr_pool_cleanup_register(
            pool,
            owned.cast(),
            Some(drop_box::<T>),
            Some(apr_pool_cleanup_null),
        )
    };
    owned
}

unsafe extern "C" fn post_config(
    _pool: *mut apr_pool_t,
    _log: *mut apr_pool_t,
    _tmp: *mut apr_pool_t,
    server: *mut server_rec,
) -> c_int {
    catch_unwind(AssertUnwindSafe(|| unsafe { prepare(server) })).unwrap_or(500)
}

unsafe fn prepare(mut server: *mut server_rec) -> c_int {
    let first = server;
    let result = (|| -> Result<(), String> {
        while !server.is_null() {
            let conf = unsafe { server_conf(server).as_mut() }
                .ok_or("missing Apache server configuration")?;
            if conf.runtime.is_none() {
                if conf.policy.enable == Some(true) {
                    let mut threaded = 0;
                    if unsafe { ap_mpm_query(AP_MPMQ_IS_THREADED as _, &mut threaded) } != 0
                        || threaded != 0
                    {
                        return Err("Rust Apache runtime currently requires the Prefork MPM".into());
                    }
                }
                let ops = RELOAD_ENGINE
                    .with(|slot| slot.borrow().as_ref().and_then(NativeOpsWeak::upgrade))
                    .unwrap_or_else(|| NativeOps::new("apache"));
                let mut runtime =
                    Runtime::from_configuration(conf.policy.runtime_configuration()?, |_| ops)?;
                if !runtime.set_transaction_profile(PROFILE)
                    || !runtime.set_event_integration_mode(crate::INTEGRATION_MODE)
                {
                    return Err("invalid Apache runtime profile".into());
                }
                if let Some(engine) = runtime.engine() {
                    let rules = engine.rules_set().ok_or("missing native ruleset")?;
                    for source in conf.policy.rules.iter().skip(1) {
                        match source {
                            RuleSource::Inline(value) => rules.add_plain(value),
                            RuleSource::File(path) => rules.add_file(path),
                        }
                        .map_err(|error| error.to_string())?;
                    }
                    let weak = engine.ops().downgrade().map_err(str::to_owned)?;
                    RELOAD_ENGINE.with(|slot| *slot.borrow_mut() = Some(weak));
                }
                conf.runtime = Some(Rc::new(runtime));
            }
            server = unsafe { (*server).next };
        }
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(_) => {
            // Metadata only: rule-parser messages can contain configuration.
            unsafe {
                ap_log_error_(
                    c"modsecurity-rust".as_ptr(),
                    0,
                    -1,
                    APLOG_ERR as _,
                    0,
                    first,
                    c"Rust ModSecurity configuration or selected MPM rejected".as_ptr(),
                )
            };
            500
        }
    }
}

fn host_error() -> Error {
    Error::with(
        ErrorCode::HostApiFailure,
        "native Apache operation failed",
        "apache",
    )
}

unsafe fn close_keepalive(r: *mut request_rec) {
    if !r.is_null() && unsafe { !(*r).connection.is_null() } {
        unsafe { (*(*r).connection).keepalive = ap_conn_keepalive_e_AP_CONN_CLOSE };
    }
}

unsafe fn mark_failed(r: *mut request_rec, saved: *mut NativeRequest) {
    unsafe { close_keepalive(r) };
    if let Some(saved) = unsafe { saved.as_mut() } {
        saved.failed = true;
        let _ = saved.session.with_dependent_mut(|_, tx| {
            tx.fail(modsecurity_core::transaction_contract::ErrorClass::Connector)
        });
    }
}

unsafe fn record_action(saved: *mut NativeRequest, action: HostAction) -> Result<(), Error> {
    let saved = unsafe { saved.as_mut() }.ok_or_else(host_error)?;
    let decision = saved.terminal.as_ref().ok_or_else(host_error)?.view();
    saved
        .session
        .with_dependent_mut(|_, tx| tx.record_host_action(&decision, action))
}
