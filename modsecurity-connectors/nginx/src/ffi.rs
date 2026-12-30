// SPDX-License-Identifier: Apache-2.0
//! NGINX ABI boundary. Configuration/request pools and callback arguments are
//! owned by NGINX. Every borrowed pointer is used only on the owning event loop.
//! No Rust reference is retained across a call that can reenter a host callback.

use crate::{
    config::{NgxLocConf, NgxMainConf, RuleSource},
    INTEGRATION_MODE,
};
use modsecurity_connector_native_engine::{NativeOps, NativeOpsWeak};
use modsecurity_core::{
    runtime::connector_runtime::Runtime,
    transaction_contract::{Profile, PHASE_MASK_ALL},
};
use ngx::{
    core::{Pool, NGX_CONF_ERROR, NGX_CONF_OK},
    ffi::*,
    http::{HttpModule, HttpModuleLocationConf, HttpModuleMainConf},
};
use std::{
    cell::RefCell,
    ffi::{c_char, c_void},
    panic::{catch_unwind, AssertUnwindSafe},
    ptr,
    rc::Rc,
};

mod request;
mod response;
mod settings;

struct Module;
// SAFETY: this module's create/lookup callbacks allocate exactly these owned
// Rust types in NGINX pools, and register their destructors using ngx::Pool.
unsafe impl HttpModuleMainConf for Module {
    type MainConf = NgxMainConf;
}
unsafe impl HttpModuleLocationConf for Module {
    type LocationConf = NgxLocConf;
}

const PROFILE: Profile<'static> = Profile {
    profile_id: 2,
    profile_name: Some("nginx"),
    connector_id: Some("nginx"),
    host_adapter_id: Some("native-nginx-http-module"),
    direct_phase_mask: PHASE_MASK_ALL,
    companion_phase_mask: 0,
    strict_post_commit_action: 1,
    private_default_binding: 0,
};

thread_local! {
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
    static RELOAD_ENGINE: RefCell<Option<NativeOpsWeak>> = const { RefCell::new(None) };
}
struct Worker {
    runtimes: Vec<Rc<Runtime<NativeOps>>>,
    next_request: u64,
}

impl HttpModule for Module {
    fn module() -> &'static ngx_module_t {
        // SAFETY: NGINX assigns module indexes during single-threaded startup;
        // subsequent callbacks borrow the descriptor without mutating it.
        unsafe { &*ptr::addr_of!(ngx_http_modsecurity_module) }
    }
    unsafe extern "C" fn create_main_conf(cf: *mut ngx_conf_t) -> *mut c_void {
        if cf.is_null() {
            return ptr::null_mut();
        }
        // SAFETY: configuration callbacks receive a live configuration pool.
        unsafe {
            Pool::from_ngx_pool((*cf).pool)
                .allocate(NgxMainConf::default())
                .cast()
        }
    }
    unsafe extern "C" fn create_loc_conf(cf: *mut ngx_conf_t) -> *mut c_void {
        if cf.is_null() {
            return ptr::null_mut();
        }
        unsafe {
            Pool::from_ngx_pool((*cf).pool)
                .allocate(NgxLocConf::default())
                .cast()
        }
    }
    unsafe extern "C" fn postconfiguration(cf: *mut ngx_conf_t) -> ngx_int_t {
        catch_unwind(AssertUnwindSafe(|| unsafe { postconfiguration(cf) }))
            .unwrap_or(NGX_ERROR as _)
    }
}

static HTTP_CONTEXT: ngx_http_module_t = ngx_http_module_t {
    preconfiguration: None,
    postconfiguration: Some(Module::postconfiguration),
    create_main_conf: Some(Module::create_main_conf),
    init_main_conf: None,
    create_srv_conf: None,
    merge_srv_conf: None,
    create_loc_conf: Some(Module::create_loc_conf),
    merge_loc_conf: Some(settings::merge),
};

#[used]
#[cfg_attr(not(test), no_mangle)]
#[allow(non_upper_case_globals)] // The NGINX loader's ABI symbol.
pub static mut ngx_http_modsecurity_module: ngx_module_t = ngx_module_t {
    ctx: &raw const HTTP_CONTEXT as _,
    commands: &raw mut settings::COMMANDS as _,
    type_: NGX_HTTP_MODULE as _,
    init_process: Some(init_worker),
    exit_process: Some(exit_worker),
    ..ngx_module_t::default()
};

// Official ngx export-table pattern, with explicit filter ordering. Placing
// inspection after the copy/headers filters and before gzip/chunking preserves
// prepared headers and plaintext body bytes. Host load tests verify this order.
#[cfg(all(feature = "export-modules", not(test)))]
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut ngx_modules: [*const ngx_module_t; 2] =
    [ptr::addr_of!(ngx_http_modsecurity_module), ptr::null()];
#[cfg(all(feature = "export-modules", not(test)))]
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut ngx_module_names: [*const c_char; 2] =
    [c"ngx_http_modsecurity_module".as_ptr(), ptr::null()];
#[cfg(all(feature = "export-modules", not(test)))]
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut ngx_module_order: [*const c_char; 9] = [
    c"ngx_http_chunked_filter_module".as_ptr(),
    c"ngx_http_v2_filter_module".as_ptr(),
    c"ngx_http_range_header_filter_module".as_ptr(),
    c"ngx_http_gzip_filter_module".as_ptr(),
    c"ngx_http_modsecurity_module".as_ptr(),
    c"ngx_http_postpone_filter_module".as_ptr(),
    c"ngx_http_ssi_filter_module".as_ptr(),
    c"ngx_http_copy_filter_module".as_ptr(),
    ptr::null(),
];

unsafe fn postconfiguration(cf: *mut ngx_conf_t) -> ngx_int_t {
    if cf.is_null() {
        return NGX_ERROR as _;
    }
    let Some(main) = Module::main_conf_mut(unsafe { &mut *cf }) else {
        return NGX_ERROR as _;
    };
    // Rules and private event files are loaded/opened by the master before
    // setuid/fork. Workers inherit independent process state and never need
    // permission to reopen private rules or evidence paths.
    let prepared = (|| -> Result<Vec<Rc<Runtime<NativeOps>>>, String> {
        let mut prepared = Vec::new();
        let mut shared =
            RELOAD_ENGINE.with(|slot| slot.borrow().as_ref().and_then(NativeOpsWeak::upgrade));
        for location in &main.locations {
            let configuration = location.runtime_configuration()?;
            let ops = shared
                .as_ref()
                .map(NativeOps::share)
                .transpose()
                .map_err(str::to_owned)?
                .unwrap_or_else(|| NativeOps::new("nginx"));
            let mut runtime = Runtime::from_configuration(configuration, |_| ops)?;
            if !runtime.set_event_integration_mode(INTEGRATION_MODE)
                || !runtime.set_transaction_profile(PROFILE)
            {
                return Err("invalid native NGINX profile".into());
            }
            if let Some(engine) = runtime.engine() {
                let rules = engine.rules_set().ok_or("missing native ruleset")?;
                for source in location.rules.iter().skip(1) {
                    match source {
                        RuleSource::Inline(value) => rules.add_plain(value),
                        RuleSource::File(value) => rules.add_file(value),
                    }
                    .map_err(|error| error.to_string())?;
                }
                if shared.is_none() {
                    shared = Some(engine.ops().share().map_err(str::to_owned)?);
                }
            }
            prepared.push(Rc::new(runtime));
        }
        if let Some(shared) = shared {
            let seed = shared.downgrade().map_err(str::to_owned)?;
            RELOAD_ENGINE.with(|slot| *slot.borrow_mut() = Some(seed));
        }
        Ok(prepared)
    })();
    let Ok(prepared) = prepared else {
        ngx::ngx_conf_log_error!(NGX_LOG_EMERG, cf, "ModSecurity native configuration failed");
        return NGX_ERROR as _;
    };
    main.runtimes = prepared;
    // SAFETY: cf.ctx is the current HTTP context; phase arrays and filter
    // pointers are mutated only during NGINX's configuration stage.
    unsafe {
        let context = (*cf).ctx.cast::<ngx_http_conf_ctx_t>();
        let core = (*(*context).main_conf.add(ngx_http_core_module.ctx_index))
            .cast::<ngx_http_core_main_conf_t>();
        for (phase, callback) in [
            (
                ngx_http_phases_NGX_HTTP_PREACCESS_PHASE,
                request::access as unsafe extern "C" fn(_) -> _,
            ),
            (
                ngx_http_phases_NGX_HTTP_LOG_PHASE,
                request::log as unsafe extern "C" fn(_) -> _,
            ),
        ] {
            let slot = ngx_array_push(&mut (*core).phases[phase as usize].handlers)
                .cast::<ngx_http_handler_pt>();
            if slot.is_null() {
                return NGX_ERROR as _;
            }
            *slot = Some(callback);
        }
        response::install();
    }
    NGX_OK as _
}

unsafe fn cycle_main(cycle: &mut ngx_cycle_t) -> Option<&mut NgxMainConf> {
    if cycle.conf_ctx.is_null() {
        return None;
    }
    // SAFETY: NGINX owns the HTTP context and its main-conf array for this
    // cycle. The returned borrow is confined to the calling lifecycle hook.
    unsafe {
        let http = (*cycle.conf_ctx.add(ngx_http_module.index)).cast::<ngx_http_conf_ctx_t>();
        if http.is_null() {
            return None;
        }
        (*(*http).main_conf.add(Module::module().ctx_index))
            .cast::<NgxMainConf>()
            .as_mut()
    }
}
unsafe extern "C" fn init_worker(cycle: *mut ngx_cycle_t) -> ngx_int_t {
    catch_unwind(AssertUnwindSafe(|| {
        let Some(cycle) = (unsafe { cycle.as_mut() }) else {
            return NGX_ERROR as _;
        };
        let Some(main) = (unsafe { cycle_main(cycle) }) else {
            return NGX_OK as _;
        };
        let runtimes = std::mem::take(&mut main.runtimes);
        WORKER.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_some() {
                return NGX_ERROR as _;
            }
            *slot = Some(Worker {
                runtimes,
                next_request: 0,
            });
            NGX_OK as _
        })
    }))
    .unwrap_or(NGX_ERROR as _)
}
unsafe extern "C" fn exit_worker(_cycle: *mut ngx_cycle_t) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        WORKER.with(|slot| drop(slot.borrow_mut().take()))
    }));
}
