// SPDX-License-Identifier: Apache-2.0
//! Apache-owned pointers are borrowed only in their live callback. Native
//! transactions remain on the child engine owner thread and one APR cleanup
//! owns each Rust allocation. No borrow crosses a reentrant filter invocation.

use crate::{
    config::ServerPolicy,
    ctx::native::NativeRequest,
    engine::{self, Client, Configuration, Fragment, Owner, ServerSpec},
};
use modsecurity_core::{
    decision::{self, OwnedDecision},
    error::{Error, ErrorCode},
    runtime::connector_runtime::{HostAction, PreparedEvents},
};
use std::{
    cell::RefCell,
    collections::{btree_map::Entry, BTreeMap},
    ffi::{c_char, c_int, c_void},
    panic::{catch_unwind, AssertUnwindSafe},
    ptr,
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, OnceLock, RwLock, Weak,
    },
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

mod buffered;
mod request;
mod response;
mod settings;

const INPUT_FILTER: &std::ffi::CStr = c"MODSECURITY_RUST_REPLAY";
const OUTPUT_FILTER: &std::ffi::CStr = c"MODSECURITY_RUST_OUT";

struct ServerConf {
    id: u64,
    policy: ServerPolicy,
    events: BTreeMap<Option<String>, PreparedEvents>,
}

impl Default for ServerConf {
    fn default() -> Self {
        Self {
            id: configuration_identity(),
            policy: ServerPolicy::default(),
            events: BTreeMap::new(),
        }
    }
}

/// Config objects contain only thread-safe data. Native fragments live solely
/// in the engine owner's registry, addressed by these startup identities.
struct DirectorySource {
    id: u64,
    policy: Arc<RwLock<ServerPolicy>>,
    server: AtomicUsize,
    rules: RwLock<Vec<crate::config::RuleSource>>,
}

struct DirConf {
    policy: Arc<RwLock<ServerPolicy>>,
    local: Arc<DirectorySource>,
    fragments: Vec<Arc<DirectorySource>>,
}

struct EffectivePolicy {
    server: u64,
    policy: ServerPolicy,
    fragments: Vec<u64>,
}

fn directory_configuration(
    policy: ServerPolicy,
    mut fragments: Vec<Arc<DirectorySource>>,
    server: usize,
) -> DirConf {
    let policy = Arc::new(RwLock::new(policy));
    let local = Arc::new(DirectorySource {
        id: configuration_identity(),
        policy: Arc::clone(&policy),
        server: AtomicUsize::new(server),
        rules: RwLock::new(Vec::new()),
    });
    // Weak entries do not outlive APR-owned configuration/request objects.
    // Pruning on each merge bounds the registry by concurrently live scopes.
    DIRECTORY_SOURCES.with(|slot| {
        let mut sources = slot.borrow_mut();
        sources.retain(|source| source.strong_count() != 0);
        sources.push(Arc::downgrade(&local));
    });
    fragments.push(Arc::clone(&local));
    DirConf {
        policy,
        local,
        fragments,
    }
}

thread_local! {
    static DIRECTORY_SOURCES: RefCell<Vec<Weak<DirectorySource>>> = const { RefCell::new(Vec::new()) };
}
static NEXT_CONFIGURATION: AtomicU64 = AtomicU64::new(0);
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);
static OWNER: OnceLock<Client> = OnceLock::new();
// Only the movable mailbox/join handle is kept here. No native object ever
// leaves its owner thread. Event supplies pconf to drop_privileges but destroys
// pchild at normal exit, so child_init attaches cleanup to that actual pool.
static PENDING_OWNER: Mutex<Option<Owner>> = Mutex::new(None);

fn configuration_identity() -> u64 {
    engine::next_identity(&NEXT_CONFIGURATION).expect("Apache configuration identity exhausted")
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
    // Apache otherwise aliases a directive-free vhost to the main config.
    // Each owner-registry server needs the merger's distinct identity.
    flags: AP_MODULE_FLAG_ALWAYS_MERGE as _,
};

unsafe extern "C" fn register_hooks(_pool: *mut apr_pool_t) {
    unsafe {
        ap_hook_post_config(
            Some(post_config),
            ptr::null(),
            ptr::null(),
            APR_HOOK_REALLY_LAST as _,
        );
        ap_hook_drop_privileges(
            Some(start_owner),
            ptr::null(),
            ptr::null(),
            APR_HOOK_REALLY_FIRST,
        );
        ap_hook_child_init(
            Some(attach_owner_cleanup),
            ptr::null(),
            ptr::null(),
            APR_HOOK_REALLY_FIRST,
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

fn effective_policy(
    server: &ServerConf,
    directory: Option<&DirConf>,
) -> Result<Option<EffectivePolicy>, String> {
    let mut policy = match directory {
        Some(directory) => directory
            .policy
            .try_read()
            .map_err(|_| "Apache directory policy is already borrowed")?
            .clone(),
        None => ServerPolicy::default(),
    };
    policy.inherit(&server.policy);
    if policy.enable != Some(true) {
        return Ok(None);
    }
    let mut fragments = Vec::new();
    if let Some(directory) = directory {
        for source in &directory.fragments {
            let rules = source
                .rules
                .try_read()
                .map_err(|_| "Apache source rules are already borrowed")?;
            if !rules.is_empty() {
                fragments.push(source.id);
            }
        }
    }
    Ok(Some(EffectivePolicy {
        server: server.id,
        policy,
        fragments,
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

unsafe fn snapshot(mut server: *mut server_rec) -> Result<Configuration, String> {
    let mut servers = Vec::new();
    let mut pointers = Vec::new();
    while !server.is_null() {
        let conf =
            unsafe { server_conf(server).as_ref() }.ok_or("missing Apache server configuration")?;
        pointers.push(server as usize);
        servers.push(ServerSpec {
            id: conf.id,
            policy: conf.policy.clone(),
            events: conf.events.clone(),
        });
        server = unsafe { (*server).next };
    }
    let mut fragments = Vec::new();
    let sources = DIRECTORY_SOURCES.with(|slot| {
        slot.borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect::<Vec<_>>()
    });
    for source in sources {
        if !pointers.contains(&source.server.load(Ordering::Relaxed)) {
            continue;
        }
        let rules = source
            .rules
            .try_read()
            .map_err(|_| "Apache source rules are already borrowed")?;
        if !rules.is_empty() {
            fragments.push(Fragment {
                id: source.id,
                rules: rules.clone(),
            });
        }
    }
    Ok(Configuration { servers, fragments })
}

#[derive(Clone, Copy)]
enum PreparationStage {
    MpmQuery,
    Policy,
    EventPreparation,
    NativeValidation,
}

unsafe fn prepare(mut server: *mut server_rec) -> c_int {
    let first = server;
    let mut stage = PreparationStage::MpmQuery;
    let result = (|| -> Result<(), String> {
        // Prefork and classic threaded MPMs use the same prepared child owner.
        // A failed or unknown query must not fall back to another runtime model.
        let mut threaded = 0;
        let query_status = unsafe { ap_mpm_query(AP_MPMQ_IS_THREADED as _, &mut threaded) };
        if !crate::config::mpm_query_allows_native_owner(query_status, threaded) {
            // Query failure diagnostics contain only the two host enum values.
            unsafe {
                ap_log_error_(
                    c"modsecurity-rust".as_ptr(),
                    0,
                    -1,
                    APLOG_ERR as _,
                    0,
                    first,
                    c"Rust ModSecurity MPM query rejected (status=%d threaded=%d)".as_ptr(),
                    query_status,
                    threaded,
                )
            };
            return Err("unsupported Apache MPM threading query".into());
        }
        let directory_sources = DIRECTORY_SOURCES.with(|slot| {
            slot.borrow()
                .iter()
                .filter_map(Weak::upgrade)
                .collect::<Vec<_>>()
        });
        while !server.is_null() {
            stage = PreparationStage::Policy;
            let conf = unsafe { server_conf(server).as_mut() }
                .ok_or("missing Apache server configuration")?;
            let mut scopes = Vec::new();
            for source in &directory_sources {
                let selected = source.server.load(Ordering::Relaxed);
                if selected == first as usize || selected == server as usize {
                    scopes.push(
                        source
                            .policy
                            .try_read()
                            .map_err(|_| "Apache scope configuration is already borrowed")?
                            .clone(),
                    );
                }
            }
            let enabled = conf.policy.enable == Some(true)
                || scopes.iter().any(|scope| scope.enable == Some(true));
            let configuration = conf.policy.runtime_configuration()?;
            if enabled {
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
                        stage = PreparationStage::Policy;
                        event_policy.phase4_log_path.clone_from(entry.key());
                        let configuration = event_policy.runtime_configuration()?;
                        stage = PreparationStage::EventPreparation;
                        entry.insert(PreparedEvents::open(&configuration)?);
                    }
                }
            } else if let Entry::Vacant(entry) =
                conf.events.entry(conf.policy.phase4_log_path.clone())
            {
                stage = PreparationStage::EventPreparation;
                entry.insert(PreparedEvents::open(&configuration)?);
            }
            server = unsafe { (*server).next };
        }
        // Master validation destroys every native handle on this same thread.
        // No Rc/native allocation is inherited by a child or stored in config.
        stage = PreparationStage::Policy;
        let configuration = unsafe { snapshot(first)? };
        stage = PreparationStage::NativeValidation;
        engine::validate_configuration(configuration)
    })();
    match result {
        Ok(()) => 0,
        Err(_) => {
            // Fixed stage metadata only. Never copy native/rule/path diagnostics.
            let message = match stage {
                PreparationStage::MpmQuery => c"Rust ModSecurity configuration or selected MPM rejected [stage=mpm-query]",
                PreparationStage::Policy => c"Rust ModSecurity configuration or selected MPM rejected [stage=policy]",
                PreparationStage::EventPreparation => c"Rust ModSecurity configuration or selected MPM rejected [stage=event-preparation]",
                PreparationStage::NativeValidation => c"Rust ModSecurity configuration or selected MPM rejected [stage=native-validation]",
            };
            unsafe {
                ap_log_error_(
                    c"modsecurity-rust".as_ptr(),
                    0,
                    -1,
                    APLOG_ERR as _,
                    0,
                    first,
                    message.as_ptr(),
                )
            };
            500
        }
    }
}

fn owner_thread_identity() -> u64 {
    // This thread is created before unixd and must leave control signals to
    // Apache's process-management thread. No process/global signal change.
    unsafe {
        let mut signals: libc::sigset_t = std::mem::zeroed();
        if libc::sigemptyset(&mut signals) != 0 {
            return 0;
        }
        for signal in [
            libc::SIGTERM,
            libc::SIGINT,
            libc::SIGHUP,
            libc::SIGUSR1,
            libc::SIGUSR2,
            libc::SIGWINCH,
            libc::SIGALRM,
        ] {
            if libc::sigaddset(&mut signals, signal) != 0 {
                return 0;
            }
        }
        if libc::pthread_sigmask(libc::SIG_BLOCK, &signals, ptr::null_mut()) != 0 {
            return 0;
        }
        u64::try_from(libc::gettid()).unwrap_or(0)
    }
}

unsafe extern "C" fn start_owner(_pool: *mut apr_pool_t, server: *mut server_rec) -> c_int {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let configuration = match snapshot(server) {
            Ok(value) => value,
            Err(_) => return 500,
        };
        let owner = match Owner::start(configuration, owner_thread_identity) {
            Ok(owner) => owner,
            Err(_) => return 500,
        };
        let client = owner.client();
        let Ok(mut pending) = PENDING_OWNER.lock() else {
            return 500;
        };
        if pending.is_some() || OWNER.set(client).is_err() {
            return 500;
        }
        *pending = Some(owner);
        0
    }))
    .unwrap_or(500)
}

unsafe extern "C" fn drop_owner(data: *mut c_void) -> apr_status_t {
    if data.is_null() {
        return APR_EGENERAL as _;
    }
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        let mut owner = Box::from_raw(data.cast::<Owner>());
        let result = owner.shutdown();
        drop(owner);
        result
    }));
    if matches!(result, Ok(Ok(()))) {
        0
    } else {
        // Fixed metadata only; no rule, request or engine diagnostic is copied.
        eprintln!("Rust ModSecurity native owner did not stop");
        APR_EGENERAL as _
    }
}

unsafe extern "C" fn attach_owner_cleanup(pool: *mut apr_pool_t, _server: *mut server_rec) {
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        if pool.is_null() {
            return false;
        }
        let Ok(mut pending) = PENDING_OWNER.lock() else {
            return false;
        };
        let Some(owner) = pending.take() else {
            return false;
        };
        let data = Box::into_raw(Box::new(owner));
        apr_pool_cleanup_register(
            pool,
            data.cast(),
            Some(drop_owner),
            Some(apr_pool_cleanup_null),
        );
        true
    }));
    if !matches!(result, Ok(true)) {
        eprintln!("Rust ModSecurity native owner cleanup unavailable");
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
        let _ = saved.session.fail();
    }
}

unsafe fn record_action(saved: *mut NativeRequest, action: HostAction) -> Result<(), Error> {
    let saved = unsafe { saved.as_mut() }.ok_or_else(host_error)?;
    let decision = saved.terminal.as_ref().ok_or_else(host_error)?;
    saved.session.record_host_action(decision, action)
}
