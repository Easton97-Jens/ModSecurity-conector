// SPDX-License-Identifier: Apache-2.0
//! Apache-owned pointers are borrowed only in their live callback. Native
//! transactions remain on their Prefork owner thread and one APR cleanup owns
//! each Rust allocation. No Rust borrow crosses a reentrant filter invocation.

use crate::{
    config::{RuleSource, ServerPolicy},
    ctx::native::NativeRequest,
};
use modsecurity_connector_native_engine::{NativeOps, NativeOpsWeak, PreparedRules};
use modsecurity_core::{
    decision::{self, OwnedDecision},
    error::{Error, ErrorCode},
    runtime::connector_runtime::{HostAction, PreparedEvents, Runtime},
    transaction_contract::{Profile, PHASE_MASK_ALL},
};
use std::{
    cell::{Cell, RefCell},
    collections::{btree_map::Entry, BTreeMap},
    ffi::{c_char, c_int, c_void},
    panic::{catch_unwind, AssertUnwindSafe},
    ptr,
    rc::{Rc, Weak},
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
    prepared_rules: Option<PreparedRules>,
    events: BTreeMap<Option<String>, PreparedEvents>,
}

/// Config sources are parsed in the master. Request-time Apache merges retain
/// these owner-thread fragments, never their file paths as a loading operation.
struct DirectorySource {
    policy: Rc<RefCell<ServerPolicy>>,
    server: Cell<usize>,
    rules: RefCell<Option<PreparedRules>>,
}

struct DirConf {
    policy: Rc<RefCell<ServerPolicy>>,
    local: Rc<DirectorySource>,
    fragments: Vec<Rc<DirectorySource>>,
}

struct EffectiveRuntime {
    policy: ServerPolicy,
    runtime: Rc<Runtime<NativeOps>>,
}

fn directory_configuration(
    policy: ServerPolicy,
    mut fragments: Vec<Rc<DirectorySource>>,
    server: usize,
) -> DirConf {
    let policy = Rc::new(RefCell::new(policy));
    let local = Rc::new(DirectorySource {
        policy: Rc::clone(&policy),
        server: Cell::new(server),
        rules: RefCell::new(None),
    });
    // Weak entries do not outlive APR-owned configuration/request objects.
    // Pruning on each merge bounds the registry by concurrently live scopes.
    DIRECTORY_SOURCES.with(|slot| {
        let mut sources = slot.borrow_mut();
        sources.retain(|source| source.strong_count() != 0);
        sources.push(Rc::downgrade(&local));
    });
    fragments.push(Rc::clone(&local));
    DirConf {
        policy,
        local,
        fragments,
    }
}

thread_local! {
    static RELOAD_ENGINE: RefCell<Option<NativeOpsWeak>> = const { RefCell::new(None) };
    static NEXT_REQUEST: Cell<u64> = const { Cell::new(0) };
    static DIRECTORY_SOURCES: RefCell<Vec<Weak<DirectorySource>>> = const { RefCell::new(Vec::new()) };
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
    create_dir_config: Some(settings::create_directory),
    merge_dir_config: Some(settings::merge_directory),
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

unsafe fn directory_conf(r: *mut request_rec) -> *mut DirConf {
    let Some(index) = (unsafe { module_index() }) else {
        return ptr::null_mut();
    };
    if r.is_null() || unsafe { (*r).per_dir_config.is_null() } {
        return ptr::null_mut();
    }
    unsafe { *(*r).per_dir_config.cast::<*mut c_void>().add(index) }.cast()
}

fn native_ops() -> NativeOps {
    RELOAD_ENGINE
        .with(|slot| slot.borrow().as_ref().and_then(NativeOpsWeak::upgrade))
        .unwrap_or_else(|| NativeOps::new("apache"))
}

fn remember_engine(ops: &NativeOps) -> Result<(), String> {
    let weak = ops.downgrade().map_err(str::to_owned)?;
    RELOAD_ENGINE.with(|slot| *slot.borrow_mut() = Some(weak));
    Ok(())
}

fn configured_runtime(mut runtime: Runtime<NativeOps>) -> Result<Rc<Runtime<NativeOps>>, String> {
    if !runtime.set_transaction_profile(PROFILE)
        || !runtime.set_event_integration_mode(crate::INTEGRATION_MODE)
    {
        return Err("invalid Apache runtime profile".into());
    }
    Ok(Rc::new(runtime))
}

fn effective_runtime(
    server: &ServerConf,
    directory: Option<&DirConf>,
) -> Result<Option<EffectiveRuntime>, String> {
    let mut policy = match directory {
        Some(directory) => directory
            .policy
            .try_borrow()
            .map_err(|_| "Apache directory policy is already borrowed")?
            .clone(),
        None => ServerPolicy::default(),
    };
    let unchanged = policy == ServerPolicy::default();
    policy.inherit(&server.policy);
    if policy.enable != Some(true) {
        return Ok(None);
    }
    if unchanged {
        return Ok(Some(EffectiveRuntime {
            policy,
            runtime: Rc::clone(
                server
                    .runtime
                    .as_ref()
                    .ok_or("Apache server runtime is not prepared")?,
            ),
        }));
    }
    let events = server
        .events
        .get(&policy.phase4_log_path)
        .ok_or("Apache scope event destination is not prepared")?;
    let ops = native_ops();
    let runtime = Runtime::from_prepared_rules(
        policy.runtime_configuration()?,
        |_| ops,
        |ops, rules, _| {
            if let Some(source) = &server.prepared_rules {
                ops.merge_prepared_rules(rules, source)?;
            }
            if let Some(directory) = directory {
                for source in &directory.fragments {
                    let source = source
                        .rules
                        .try_borrow()
                        .map_err(|_| "Apache prepared source is already borrowed")?;
                    if let Some(source) = source.as_ref() {
                        ops.merge_prepared_rules(rules, source)?;
                    }
                }
            }
            Ok(())
        },
        events,
    )?;
    Ok(Some(EffectiveRuntime {
        policy,
        runtime: configured_runtime(runtime)?,
    }))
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
        // Rc/native handles and request-time directory merging belong to one
        // Prefork thread. Refuse threaded MPMs before any request can read them.
        let mut threaded = 0;
        if unsafe { ap_mpm_query(AP_MPMQ_IS_THREADED as _, &mut threaded) } != 0 || threaded != 0 {
            return Err("Rust Apache runtime currently requires the Prefork MPM".into());
        }
        let directory_sources = DIRECTORY_SOURCES.with(|slot| {
            slot.borrow()
                .iter()
                .filter_map(Weak::upgrade)
                .collect::<Vec<_>>()
        });
        while !server.is_null() {
            let conf = unsafe { server_conf(server).as_mut() }
                .ok_or("missing Apache server configuration")?;
            if conf.runtime.is_none() {
                let mut ops = native_ops();
                if !conf.policy.rules.is_empty() {
                    let mut rules = ops.prepare_rules()?;
                    for source in &conf.policy.rules {
                        match source {
                            RuleSource::Inline(value) => rules.add_inline(value),
                            RuleSource::File(path) => rules.add_file(path),
                        }
                        .map_err(|_| "Apache rule source was rejected".to_owned())?;
                    }
                    remember_engine(&ops)?;
                    conf.prepared_rules = Some(rules);
                }
                let mut scopes = Vec::new();
                for source in &directory_sources {
                    if source.server.get() == first as usize
                        || source.server.get() == server as usize
                    {
                        scopes.push(
                            source
                                .policy
                                .try_borrow()
                                .map_err(|_| "Apache scope configuration is already borrowed")?
                                .clone(),
                        );
                    }
                }
                let enabled = conf.policy.enable == Some(true)
                    || scopes.iter().any(|scope| scope.enable == Some(true));
                let configuration = conf.policy.runtime_configuration()?;
                if enabled {
                    // Prepare every configured destination of an applicable
                    // scope in the master. No request chooses a new file path.
                    let mut event_policy = conf.policy.clone();
                    event_policy.enable = Some(true);
                    if event_policy.rules.is_empty() {
                        event_policy.rules = scopes
                            .iter()
                            .find(|scope| !scope.rules.is_empty())
                            .ok_or("enabled Apache scopes require configured rules")?
                            .rules
                            .clone();
                    }
                    let mut paths = vec![conf.policy.phase4_log_path.clone()];
                    paths.extend(
                        scopes
                            .iter()
                            .filter_map(|scope| scope.phase4_log_path.clone())
                            .map(Some),
                    );
                    for path in paths {
                        if let Entry::Vacant(entry) = conf.events.entry(path) {
                            event_policy.phase4_log_path.clone_from(entry.key());
                            let events =
                                PreparedEvents::open(&event_policy.runtime_configuration()?)?;
                            entry.insert(events);
                        }
                    }
                } else {
                    conf.events.insert(
                        conf.policy.phase4_log_path.clone(),
                        PreparedEvents::open(&configuration)?,
                    );
                }
                let events = conf
                    .events
                    .get(&conf.policy.phase4_log_path)
                    .ok_or("Apache server events were not prepared")?;
                let runtime = Runtime::from_prepared_rules(
                    configuration,
                    |_| ops,
                    |ops, rules, _| {
                        if let Some(source) = &conf.prepared_rules {
                            ops.merge_prepared_rules(rules, source)?;
                        }
                        Ok(())
                    },
                    events,
                )?;
                conf.runtime = Some(configured_runtime(runtime)?);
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
