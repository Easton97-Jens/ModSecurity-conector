// SPDX-License-Identifier: Apache-2.0
//! Selected-build native lighttpd plugin. Core owns all engine policy and phases.

mod view;

#[cfg(feature = "native-rust-host-abi2")]
mod owner;
#[cfg(feature = "native-rust-host-abi2")]
mod owner_slot;
#[cfg(feature = "native-rust-host-abi2")]
use owner::request_reset;

#[cfg(all(test, feature = "native-rust-host-abi2"))]
use owner_slot::{publish_request_owner, reset_request_owner};
#[cfg(all(test, feature = "native-rust-host-abi2"))]
mod owner_slot_tests;

#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::all
)]
mod ffi {
    // Generated from the selected lighttpd SDK, including its generated config.
    // The original BSD notices remain with the selected external host source.
    include!(concat!(env!("OUT_DIR"), "/lighttpd.rs"));
}

use modsecurity_connector_native_engine::host_runtime::{HostRuntime, HostSession};
use modsecurity_core::{
    body_policy::BodyMode,
    decision::{self, DecisionKind, OwnedDecision},
    decision_action::DecisionAction,
    error::ErrorCode,
    late_intervention::{self, LateInterventionAction},
    options::Phase4Mode,
    response::Response,
    runtime::connector_runtime::{self, valid_trusted_provenance_text, HostAction, RuntimeConfig},
    transaction_contract::ErrorClass,
};
use std::{
    cell::{Cell, RefCell},
    ffi::{c_int, c_void, CStr},
    mem::size_of,
    panic::{catch_unwind, AssertUnwindSafe},
    ptr,
    rc::Rc,
    slice, str,
    thread::{self, ThreadId},
};
use zeroize::Zeroizing;

const GO: ffi::handler_t = ffi::handler_t_HANDLER_GO_ON;
const FINISHED: ffi::handler_t = ffi::handler_t_HANDLER_FINISHED;
const WAIT: ffi::handler_t = ffi::handler_t_HANDLER_WAIT_FOR_EVENT;
const ERROR: ffi::handler_t = ffi::handler_t_HANDLER_ERROR;
const BODY_CONTINUE: ffi::plugin_body_hook_result =
    ffi::plugin_body_hook_result_PLUGIN_BODY_HOOK_CONTINUE;
const BODY_ERROR: ffi::plugin_body_hook_result =
    ffi::plugin_body_hook_result_PLUGIN_BODY_HOOK_ERROR;
const BODY_ABORT: ffi::plugin_body_hook_result =
    ffi::plugin_body_hook_result_PLUGIN_BODY_HOOK_ABORT;

// lighttpd frees this entire allocation with free() after cleanup and cvlist.
// Keep Rust-owned values in a separate Box, never in the C-freed allocation.
#[repr(C)]
struct PluginData {
    base: ffi::plugin_data_base,
    descriptor: ffi::plugin,
    state: *mut Rc<State>,
}

struct State {
    owner: ThreadId,
    engine: RefCell<Option<HostRuntime>>,
    expose: Cell<bool>,
    next: Cell<u64>,
    run_id: Option<String>,
}

struct Context {
    session: HostSession,
    engine: HostRuntime,
    decision: OwnedDecision,
    identity: String,
    request_offset: i64,
    response_offset: i64,
    output_prefix_written: i64,
    output_prefix_pending: i64,
    request_done: bool,
    response_started: bool,
    response_done: bool,
    terminal: bool,
    failed: bool,
    gate_rejected: bool,
}

type ContextSlot = Rc<RefCell<Context>>;

enum Action {
    Continue,
    Deny(i32),
    Redirect(i32, Zeroizing<Vec<u8>>),
    Abort,
    LogOnly,
}

fn descriptor() -> ffi::plugin {
    ffi::plugin {
        name: c"msconnector".as_ptr(),
        version: ffi::MSCONNECTOR_SELECTED_PLUGIN_VERSION as usize,
        init: Some(initialize),
        cleanup: Some(cleanup),
        set_defaults: Some(set_defaults),
        handle_uri_clean: Some(request_headers),
        handle_response_start: Some(response_headers),
        handle_request_reset: Some(request_reset),
        handle_request_body: Some(request_body),
        handle_response_body: Some(response_body),
        handle_response_abort: Some(response_abort),
        ..ffi::plugin::default()
    }
}

/// Register the selected patched lighttpd plugin descriptor.
///
/// # Safety
/// The selected lighttpd loader supplies exclusive writable storage for its
/// actual plugin struct. The generated version tag keeps stock ABI loading out.
#[no_mangle]
pub unsafe extern "C" fn mod_msconnector_plugin_init(plugin: *mut ffi::plugin) -> c_int {
    if plugin.is_null() {
        return -1;
    }
    match catch_unwind(AssertUnwindSafe(|| unsafe { plugin.write(descriptor()) })) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

unsafe extern "C" fn initialize() -> *mut c_void {
    catch_unwind(AssertUnwindSafe(|| {
        let run_id = match std::env::var("MSCONNECTOR_LIGHTTPD_NATIVE_RUN_ID") {
            Ok(value) if valid_trusted_provenance_text(&value) => Some(value),
            Err(std::env::VarError::NotPresent) => None,
            _ => return ptr::null_mut(),
        };
        // SAFETY: this POD allocation has a generated SDK prefix; the host
        // assigns its id/lib and later owns free(). All Rust values are boxed.
        let data = unsafe { libc::calloc(1, size_of::<PluginData>()) }.cast::<PluginData>();
        if data.is_null() {
            return ptr::null_mut();
        }
        let state = Rc::new(State {
            owner: thread::current().id(),
            engine: RefCell::new(None),
            expose: Cell::new(false),
            next: Cell::new(0),
            run_id,
        });
        unsafe {
            ptr::addr_of_mut!((*data).descriptor).write(descriptor());
            (*data).base.self_ = ptr::addr_of!((*data).descriptor);
            (*data).state = Box::into_raw(Box::new(state));
        }
        data.cast()
    }))
    .unwrap_or(ptr::null_mut())
}

unsafe extern "C" fn cleanup(data: *mut c_void) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(data) = unsafe { data.cast::<PluginData>().as_mut() } {
            let state = std::mem::replace(&mut data.state, ptr::null_mut());
            if !state.is_null() {
                // SAFETY: initialize allocated exactly this one Box; take it
                // once, before the host frees cvlist and the POD allocation.
                drop(unsafe { Box::from_raw(state) });
            }
        }
    }));
}

unsafe fn state(data: *mut c_void) -> Result<Rc<State>, ()> {
    let data = unsafe { data.cast::<PluginData>().as_ref() }.ok_or(())?;
    let state = unsafe { data.state.as_ref() }.ok_or(())?;
    if state.owner != thread::current().id() {
        return Err(());
    }
    Ok(Rc::clone(state))
}

unsafe fn slot(request: *mut ffi::request_st, data: *mut c_void) -> Result<*mut *mut c_void, ()> {
    let request = unsafe { request.as_ref() }.ok_or(())?;
    let data = unsafe { data.cast::<PluginData>().as_ref() }.ok_or(())?;
    if data.base.id <= 0 || request.plugin_ctx.is_null() {
        return Err(());
    }
    // SAFETY: lighttpd assigns this plugin id and allocates its per-request
    // plugin_ctx table. No pointer to a table entry survives a host action.
    Ok(unsafe { request.plugin_ctx.add(data.base.id as usize) })
}

unsafe fn context(
    request: *mut ffi::request_st,
    data: *mut c_void,
) -> Result<Option<ContextSlot>, ()> {
    let pointer = unsafe { *slot(request, data)? }.cast::<ContextSlot>();
    Ok(unsafe { pointer.as_ref() }.map(Rc::clone))
}

fn key(name: &'static CStr, kind: ffi::config_values_type_t) -> ffi::config_plugin_keys_t {
    ffi::config_plugin_keys_t {
        k: name.as_ptr(),
        klen: name.to_bytes().len() as u8,
        ktype: kind as u8,
        scope: ffi::config_scope_type_t_T_CONFIG_SCOPE_SERVER as u8,
    }
}

unsafe extern "C" fn set_defaults(server: *mut ffi::server, data: *mut c_void) -> ffi::handler_t {
    let result = catch_unwind(AssertUnwindSafe(|| unsafe { configure(server, data) }));
    match result {
        Ok(Ok(())) => GO,
        _ => ERROR,
    }
}

fn validate_body_policy(configuration: &RuntimeConfig, gate: Option<&str>) -> Result<(), ()> {
    let policy = configuration.body_policy();
    if !matches!(
        policy.request_body_mode,
        BodyMode::None | BodyMode::Streaming
    ) || !matches!(
        policy.response_body_mode,
        BodyMode::None | BodyMode::Streaming
    ) || (policy.request_body_mode == BodyMode::Streaming && gate != Some("pre-upstream"))
        || (policy.request_body_mode != BodyMode::Streaming && gate.is_some_and(|g| !g.is_empty()))
        || (configuration.phase4_mode() == Phase4Mode::Strict
            && policy.response_body_mode != BodyMode::Streaming)
    {
        return Err(());
    }
    Ok(())
}

unsafe fn configure(server: *mut ffi::server, data: *mut c_void) -> Result<(), ()> {
    if server.is_null() {
        return Err(());
    }
    let state = unsafe { state(data) }?;
    let keys = [
        key(
            c"msconnector.enabled",
            ffi::config_values_type_t_T_CONFIG_BOOL,
        ),
        key(
            c"msconnector.config-file",
            ffi::config_values_type_t_T_CONFIG_STRING,
        ),
        key(
            c"msconnector.expose-host-transaction-id",
            ffi::config_values_type_t_T_CONFIG_BOOL,
        ),
        key(
            c"msconnector.request-body-gate",
            ffi::config_values_type_t_T_CONFIG_STRING,
        ),
        ffi::config_plugin_keys_t::default(),
    ];
    if unsafe {
        ffi::config_plugin_values_init(server, data, keys.as_ptr(), c"mod_msconnector".as_ptr())
    } == 0
    {
        return Err(());
    }
    let base = unsafe { &*data.cast::<ffi::plugin_data_base>() };
    let mut enabled = false;
    let mut expose = false;
    let mut path = None;
    let mut gate = None;
    if base.nconfig > 0 && !base.cvlist.is_null() && unsafe { (*base.cvlist).v.u2[1] } != 0 {
        let start = unsafe { (*base.cvlist).v.u2[0] } as usize;
        let mut terminated = false;
        for index in 0..=4 {
            // SAFETY: config_plugin_values_init owns this bounded native list
            // of the four selected keys and its terminating k_id=-1 entry.
            let value = unsafe { &*base.cvlist.add(start + index) };
            match value.k_id {
                -1 => {
                    terminated = true;
                    break;
                }
                0 => enabled = unsafe { value.v.u } != 0,
                2 => expose = unsafe { value.v.u } != 0,
                1 | 3 => {
                    let buffer = unsafe { value.v.b.as_ref() }.ok_or(())?;
                    let text =
                        str::from_utf8(unsafe { view::buffer(buffer, 4096) }?).map_err(|_| ())?;
                    if value.k_id == 1 {
                        path = Some(text);
                    } else {
                        gate = Some(text);
                    }
                }
                _ => return Err(()),
            }
        }
        if !terminated {
            return Err(());
        }
    }
    if !enabled {
        return Ok(());
    }
    let configuration = RuntimeConfig::load("lighttpd", path.filter(|s| !s.is_empty()).ok_or(())?)
        .map_err(|_| ())?;
    validate_body_policy(&configuration, gate)?;
    // Native hosts configure on their single owner thread before serving or
    // forking workers, retaining parsed rules through privilege changes. A
    // fork inherits independent process memory; no engine crosses a thread.
    let runtime = HostRuntime::prepare(configuration, "lighttpd-patched").map_err(|_| ())?;
    *state.engine.try_borrow_mut().map_err(|_| ())? = Some(runtime);
    state.expose.set(expose);
    Ok(())
}

fn guarded_request(
    request: *mut ffi::request_st,
    data: *mut c_void,
    operation: impl FnOnce() -> Result<ffi::handler_t, ()>,
) -> ffi::handler_t {
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(Ok(result)) => result,
        _ => catch_unwind(AssertUnwindSafe(|| unsafe {
            technical_failure(request, data)
        }))
        .unwrap_or(ERROR),
    }
}

fn guarded_body(
    request: *mut ffi::request_st,
    data: *mut c_void,
    operation: impl FnOnce() -> Result<ffi::plugin_body_hook_result, ()>,
) -> ffi::plugin_body_hook_result {
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(Ok(result)) => result,
        _ => {
            let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
                technical_failure(request, data)
            }));
            BODY_ERROR
        }
    }
}

unsafe fn technical_failure(request: *mut ffi::request_st, data: *mut c_void) -> ffi::handler_t {
    if request.is_null() {
        return ERROR;
    }
    let Ok(state) = (unsafe { state(data) }) else {
        return ERROR;
    };
    let Ok(found) = (unsafe { context(request, data) }) else {
        return ERROR;
    };
    let mut committed = unsafe { (*request).resp_header_len } != 0;
    let mut reset_response = false;
    if let Some(context) = &found {
        let Ok(mut context) = context.try_borrow_mut() else {
            return ERROR;
        };
        if context.failed || context.terminal {
            return ERROR;
        }
        let Ok((headers, body)) = (unsafe { output_state(request, &context) }) else {
            return ERROR;
        };
        committed = headers;
        reset_response = context.response_started;
        if context.response_started
            && context
                .session
                .with_transaction_mut(|tx| tx.set_response_commit_state(headers, body))
                .is_err()
        {
            return ERROR;
        }
        context.failed = true;
        context.terminal = true;
        if context
            .session
            .with_transaction_mut(|tx| tx.fail(ErrorClass::Connector))
            .is_err()
        {
            return ERROR;
        }
    }
    if committed {
        return ERROR;
    }
    let status = {
        let Ok(engine) = state.engine.try_borrow() else {
            return ERROR;
        };
        connector_runtime::error_http_status(
            engine.as_ref().map(HostRuntime::configuration),
            ErrorCode::HostApiFailure,
        )
    };
    if reset_response {
        unsafe { ffi::http_response_reset(request) };
    }
    let result = unsafe { ffi::http_status_set_err(request, status) };
    if result == ERROR {
        return ERROR;
    }
    if let Some(context) = found {
        let Ok(mut context) = context.try_borrow_mut() else {
            return ERROR;
        };
        if context
            .session
            .with_transaction_mut(|tx| tx.record_failure_host_action(status, false))
            .is_err()
        {
            return ERROR;
        }
    }
    result
}

unsafe fn emit_identity(
    request: *mut ffi::request_st,
    state: &State,
    identity: &str,
) -> Result<(), ()> {
    if !state.expose.get() {
        return Ok(());
    }
    if request.is_null() || unsafe { (*request).resp_header_len } != 0 {
        return Err(());
    }
    let name = c"X-Msconnector-Host-Transaction-Id";
    let length = u32::try_from(identity.len()).map_err(|_| ())?;
    unsafe {
        ffi::http_header_response_set(
            request,
            ffi::http_header_e_HTTP_HEADER_OTHER,
            name.as_ptr(),
            name.to_bytes().len() as u32,
            identity.as_ptr().cast(),
            length,
        )
    };
    Ok(())
}

fn action(context: &Context, committed: bool, body_started: bool) -> Result<Action, ()> {
    let decision = context.decision.view();
    if !decision::is_disruptive(Some(&decision)) {
        return Ok(Action::Continue);
    }
    if committed
        && context
            .session
            .with_transaction(|tx| tx.can_continue_committed_safe_response(&decision))
    {
        return Ok(Action::LogOnly);
    }
    if decision.body_limit != 0 {
        return if committed {
            Ok(Action::Abort)
        } else {
            Ok(Action::Deny(decision.http_status))
        };
    }
    if committed && matches!(decision.kind, DecisionKind::Deny | DecisionKind::Redirect) {
        return match late_intervention::resolve(
            None,
            true,
            body_started,
            context.engine.configuration().phase4_mode() == Phase4Mode::Strict,
        ) {
            LateInterventionAction::LogOnly => Ok(Action::LogOnly),
            _ => Ok(Action::Abort),
        };
    }
    match decision.kind {
        DecisionKind::Deny
            if modsecurity_core::block_statuses::is_allowed(decision.http_status) =>
        {
            Ok(Action::Deny(decision.http_status))
        }
        DecisionKind::Redirect => {
            let url = decision.redirect_url.ok_or(())?;
            if !matches!(decision.http_status, 301 | 302 | 303 | 307 | 308)
                || url.is_empty()
                || url.len() > 4096
                || url.bytes().any(|b| b <= 32 || b == 127)
            {
                return Err(());
            }
            Ok(Action::Redirect(
                decision.http_status,
                Zeroizing::new(url.as_bytes().to_vec()),
            ))
        }
        DecisionKind::Drop | DecisionKind::ConnectionAbort => Ok(Action::Abort),
        _ => Err(()),
    }
}

unsafe fn apply_decision(
    request: *mut ffi::request_st,
    state: &State,
    context: &ContextSlot,
) -> Result<ffi::handler_t, ()> {
    let (committed, body_started) = {
        let context = context.try_borrow().map_err(|_| ())?;
        unsafe { output_state(request, &context) }?
    };
    let (selected, response_started, identity) = {
        let mut context = context.try_borrow_mut().map_err(|_| ())?;
        let selected = action(&context, committed, body_started)?;
        if matches!(selected, Action::Continue) {
            return Ok(GO);
        }
        // Close reentry before calling any host function. The Rc retains the
        // original Core session even if a host action resets its request slot.
        context.terminal = true;
        (selected, context.response_started, context.identity.clone())
    };
    let (result, actual, status, transport, aborted) = match selected {
        Action::Continue => return Ok(GO),
        Action::LogOnly => (
            GO,
            DecisionAction::LogOnly,
            unsafe { (*request).http_status },
            "log_only",
            false,
        ),
        Action::Abort => {
            if unsafe { ffi::http_chunk_msconnector_abort_response(request) } == 0 {
                return Err(());
            }
            (
                ERROR,
                DecisionAction::AbortConnection,
                if committed {
                    unsafe { (*request).http_status }
                } else {
                    0
                },
                "connection_aborted",
                true,
            )
        }
        Action::Deny(status) => {
            if committed || !modsecurity_core::block_statuses::is_allowed(status) {
                return Err(());
            }
            if response_started {
                unsafe { ffi::http_response_reset(request) };
            }
            let result = if response_started {
                unsafe { ffi::http_status_set_err_fin(request, status) }
            } else {
                unsafe { ffi::http_status_set_err(request, status) }
            };
            if result == ERROR {
                return Err(());
            }
            unsafe { emit_identity(request, state, &identity) }?;
            (
                result,
                DecisionAction::Deny,
                unsafe { (*request).http_status },
                "http_status",
                false,
            )
        }
        Action::Redirect(status, location) => {
            if committed {
                return Err(());
            }
            unsafe {
                ffi::http_response_reset(request);
                (*request).handler_module = ptr::null_mut();
                (*request).http_status = status;
                (*request).resp_body_finished = 1;
                ffi::http_header_response_set(
                    request,
                    ffi::http_header_e_HTTP_HEADER_LOCATION,
                    c"Location".as_ptr(),
                    8,
                    location.as_ptr().cast(),
                    location.len() as u32,
                );
                ffi::http_header_response_set(
                    request,
                    ffi::http_header_e_HTTP_HEADER_CONTENT_LENGTH,
                    c"Content-Length".as_ptr(),
                    14,
                    c"0".as_ptr(),
                    1,
                );
                emit_identity(request, state, &identity)?;
            }
            (
                FINISHED,
                DecisionAction::Redirect,
                status,
                "http_status",
                false,
            )
        }
    };
    let mut context = context.try_borrow_mut().map_err(|_| ())?;
    let Context {
        session, decision, ..
    } = &mut *context;
    let mut decision = decision.view();
    if committed {
        decision.late_intervention = 1;
    }
    let outcome = HostAction {
        actual_action: actual,
        visible_http_status: status,
        transport_result: transport,
        connection_aborted: aborted,
    };
    // The audit borrows only Rust-owned decision strings; no host function is
    // called during this bounded Core borrow.
    session
        .with_transaction_mut(|tx| tx.record_host_action(&decision, outcome))
        .map_err(|_| ())?;
    Ok(result)
}

unsafe extern "C" fn request_headers(
    request: *mut ffi::request_st,
    data: *mut c_void,
) -> ffi::handler_t {
    guarded_request(request, data, || unsafe { begin_request(request, data) })
}

unsafe fn begin_request(
    request: *mut ffi::request_st,
    data: *mut c_void,
) -> Result<ffi::handler_t, ()> {
    if request.is_null() {
        return Err(());
    }
    let state = unsafe { state(data) }?;
    let engine = state.engine.try_borrow().map_err(|_| ())?.clone();
    let Some(engine) = engine.filter(|e| e.configuration().snapshot().enabled) else {
        return Ok(GO);
    };
    if unsafe { (*request).http_version } > ffi::http_version_t_HTTP_VERSION_1_1 {
        return Ok(unsafe { ffi::http_status_set_err(request, 501) });
    }
    if let Some(context) = unsafe { context(request, data) }? {
        return unsafe { gate_request(request, data, &state, &context) };
    }
    let next = state.next.get().checked_add(1).ok_or(())?;
    state.next.set(next);
    let identity = format!("lighttpd-{}-{next}", std::process::id());
    let mut decision = OwnedDecision::new();
    let session = {
        let native = unsafe { &*request };
        let headers =
            unsafe { view::headers(&native.rqst_headers, &engine.configuration().limits()) }?;
        let mapped = unsafe { view::request(native, &headers) }?;
        engine
            .begin(&mapped, &identity, state.run_id.as_deref(), &mut decision)
            .map_err(|_| ())?
    };
    let context = Rc::new(RefCell::new(Context {
        session,
        engine,
        decision,
        identity,
        request_offset: 0,
        response_offset: 0,
        output_prefix_written: 0,
        output_prefix_pending: 0,
        request_done: false,
        response_started: false,
        response_done: false,
        terminal: false,
        failed: false,
        gate_rejected: false,
    }));
    let target = unsafe { slot(request, data) }?;
    #[cfg(not(feature = "native-rust-host-abi2"))]
    unsafe {
        *target = Box::into_raw(Box::new(Rc::clone(&context))).cast()
    };
    #[cfg(feature = "native-rust-host-abi2")]
    unsafe { owner::publish_request_context(request, data, target, Rc::clone(&context)) }?;
    let result = unsafe { apply_decision(request, &state, &context) }?;
    if result != GO {
        return Ok(result);
    }
    unsafe { gate_request(request, data, &state, &context) }
}

unsafe fn finish_request(
    request: *mut ffi::request_st,
    state: &State,
    context: &ContextSlot,
) -> Result<ffi::handler_t, ()> {
    {
        let mut context = context.try_borrow_mut().map_err(|_| ())?;
        if context.request_done {
            return Ok(GO);
        }
        let Context {
            session, decision, ..
        } = &mut *context;
        session
            .with_transaction_mut(|tx| tx.finish_request_body(decision))
            .map_err(|_| ())?;
        context.request_done = true;
    }
    unsafe { apply_decision(request, state, context) }
}

unsafe fn gate_request(
    request: *mut ffi::request_st,
    _data: *mut c_void,
    state: &State,
    context: &ContextSlot,
) -> Result<ffi::handler_t, ()> {
    {
        let context = context.try_borrow().map_err(|_| ())?;
        if context.failed {
            return Err(());
        }
        if context.terminal || context.gate_rejected {
            return Ok(FINISHED);
        }
        if context.request_done
            || context
                .engine
                .configuration()
                .body_policy()
                .request_body_mode
                == BodyMode::None
        {
            return Ok(GO);
        }
    }
    if unsafe { (*request).reqbody_length } == 0 {
        return unsafe { finish_request(request, state, context) };
    }
    let flags = ffi::MSCONNECTOR_SELECTED_REQUEST_STREAM_FLAGS as u16;
    let conflict = unsafe { (*request).conf.stream_request_body } & flags != 0
        || !unsafe {
            ffi::http_header_request_get(
                request,
                ffi::http_header_e_HTTP_HEADER_INCREMENTAL,
                c"Incremental".as_ptr(),
                11,
            )
        }
        .is_null()
        || !unsafe {
            ffi::http_header_request_get(
                request,
                ffi::http_header_e_HTTP_HEADER_UPGRADE,
                c"Upgrade".as_ptr(),
                7,
            )
        }
        .is_null();
    if conflict {
        context.try_borrow_mut().map_err(|_| ())?.gate_rejected = true;
        return Ok(unsafe { ffi::http_status_set_err(request, 501) });
    }
    // The real reader can synchronously reenter our body callback. No RefCell
    // guard, host reference or slot-entry borrow crosses this call.
    let read = unsafe { (*request).con.as_ref() }
        .and_then(|c| c.reqbody_read)
        .ok_or(())?;
    let result = unsafe { read(request) };
    if result != GO {
        return Ok(result);
    }
    let context = context.try_borrow().map_err(|_| ())?;
    Ok(if context.request_done { GO } else { WAIT })
}

unsafe extern "C" fn request_body(
    request: *mut ffi::request_st,
    queue: *const ffi::chunkqueue,
    offset: ffi::off_t,
    length: ffi::off_t,
    stream_offset: ffi::off_t,
    eos: c_int,
    data: *mut c_void,
) -> ffi::handler_t {
    guarded_request(request, data, || {
        let state = unsafe { state(data) }?;
        let Some(context) = (unsafe { context(request, data) })? else {
            return Ok(GO);
        };
        {
            let mut context = context.try_borrow_mut().map_err(|_| ())?;
            if context.failed {
                return Err(());
            }
            if context.terminal || context.gate_rejected {
                return Ok(FINISHED);
            }
            if context.request_done
                || context
                    .engine
                    .configuration()
                    .body_policy()
                    .request_body_mode
                    == BodyMode::None
            {
                return Ok(GO);
            }
            if !matches!(eos, 0 | 1)
                || length < 0
                || stream_offset != context.request_offset
                || stream_offset < 0
            {
                return Err(());
            }
            let next = stream_offset.checked_add(length).ok_or(())?;
            let queue = unsafe { queue.as_ref() }.ok_or(())?;
            unsafe {
                view::body_range(queue, offset, length, |bytes| {
                    context
                        .session
                        .with_transaction_mut(|tx| tx.append_request_body_chunk(bytes))
                        .map_err(|_| ())
                })
            }?;
            context.request_offset = next;
        }
        if eos != 0 {
            unsafe { finish_request(request, &state, &context) }
        } else {
            Ok(GO)
        }
    })
}

unsafe extern "C" fn response_headers(
    request: *mut ffi::request_st,
    data: *mut c_void,
) -> ffi::handler_t {
    guarded_request(request, data, || unsafe { begin_response(request, data) })
}

unsafe fn begin_response(
    request: *mut ffi::request_st,
    data: *mut c_void,
) -> Result<ffi::handler_t, ()> {
    if request.is_null() {
        return Err(());
    }
    let state = unsafe { state(data) }?;
    let Some(context) = (unsafe { context(request, data) })? else {
        return Ok(GO);
    };
    let status = unsafe { (*request).http_status };
    if (100..200).contains(&status) {
        return Ok(GO);
    }
    let identity = {
        let context = context.try_borrow().map_err(|_| ())?;
        if context.failed || context.terminal || context.gate_rejected || context.response_started {
            let identity = context.identity.clone();
            drop(context);
            unsafe { emit_identity(request, &state, &identity) }?;
            return Ok(GO);
        }
        context.identity.clone()
    };
    {
        let mut context = context.try_borrow_mut().map_err(|_| ())?;
        let native = unsafe { &*request };
        if native.resp_header_len != 0 {
            return Err(());
        }
        let (written, pending) = unsafe { response_baseline(native) }?;
        context.output_prefix_written = written;
        context.output_prefix_pending = pending;
        let headers = unsafe {
            view::headers(
                &native.resp_headers,
                &context.engine.configuration().limits(),
            )
        }?;
        let version = unsafe { ffi::http_version_buf(native.http_version).as_ref() }.ok_or(())?;
        let version = unsafe { view::buffer(version, 16) }?;
        let response = Response {
            status,
            http_version: Some(version),
            headers: &headers,
            body: modsecurity_core::request::Bytes::EMPTY,
        };
        let Context {
            session, decision, ..
        } = &mut *context;
        session
            .with_transaction_mut(|tx| tx.process_response_headers(&response, decision))
            .map_err(|_| ())?;
        context.response_started = true;
    }
    unsafe { emit_identity(request, &state, &identity) }?;
    let result = unsafe { apply_decision(request, &state, &context) }?;
    if result != GO {
        return Ok(result);
    }
    {
        let mut borrow = context.try_borrow_mut().map_err(|_| ())?;
        if known_empty_entity(unsafe { &*request })
            && !borrow.response_done
            && borrow
                .engine
                .configuration()
                .body_policy()
                .response_body_mode
                == BodyMode::Streaming
        {
            // A complete final HEAD/204/304 response has no logical entity.
            // Content-Length on HEAD describes the selected representation,
            // not an entity whose bytes still have to arrive from the origin.
            unsafe { synchronize_commit(request, &mut borrow) }?;
            let Context {
                session, decision, ..
            } = &mut *borrow;
            session
                .with_transaction_mut(|tx| tx.finish_response_body(decision))
                .map_err(|_| ())?;
            borrow.response_done = true;
        }
    }
    unsafe { apply_decision(request, &state, &context) }
}

fn known_empty_entity(native: &ffi::request_st) -> bool {
    native.resp_body_started != 0
        && native.http_status >= 200
        && (native.http_method == ffi::http_method_t_HTTP_METHOD_HEAD
            || matches!(native.http_status, 204 | 304))
}

fn commitment(
    written: i64,
    prefix: i64,
    pending: i64,
    header_length: u32,
) -> Result<(bool, bool), ()> {
    if written < 0 || prefix < 0 || pending < 0 {
        return Err(());
    }
    if header_length == 0 {
        return Ok((false, false));
    }
    let headers = i64::from(header_length);
    if written < prefix || headers < pending {
        return Err(());
    }
    let first_final = prefix.checked_add(pending).ok_or(())?;
    let body_start = prefix.checked_add(headers).ok_or(())?;
    Ok((written > first_final, written > body_start))
}

unsafe fn response_baseline(native: &ffi::request_st) -> Result<(i64, i64), ()> {
    let connection = unsafe { native.con.as_ref() }.ok_or(())?;
    let queue = unsafe { connection.write_queue.as_ref() }.ok_or(())?;
    let pending = if ptr::eq(queue, &native.write_queue) {
        0
    } else {
        // The selected H1 SDK isolates an unsent informational remainder in
        // this queue, then prepends it to the final serialized header buffer.
        queue
            .bytes_in
            .checked_sub(queue.bytes_out)
            .filter(|n| *n >= 0)
            .ok_or(())?
    };
    if native.write_queue.bytes_out < 0 {
        return Err(());
    }
    Ok((native.write_queue.bytes_out, pending))
}

unsafe fn output_state(
    request: *const ffi::request_st,
    context: &Context,
) -> Result<(bool, bool), ()> {
    let native = unsafe { request.as_ref() }.ok_or(())?;
    commitment(
        native.write_queue.bytes_out,
        context.output_prefix_written,
        context.output_prefix_pending,
        native.resp_header_len,
    )
}

unsafe fn synchronize_commit(
    request: *const ffi::request_st,
    context: &mut Context,
) -> Result<(), ()> {
    let (headers, body) = unsafe { output_state(request, context) }?;
    context
        .session
        .with_transaction_mut(|tx| tx.set_response_commit_state(headers, body))
        .map_err(|_| ())
}

unsafe extern "C" fn response_body(
    request: *mut ffi::request_st,
    bytes: *const u8,
    length: usize,
    stream_offset: ffi::off_t,
    eos: c_int,
    data: *mut c_void,
) -> ffi::plugin_body_hook_result {
    guarded_body(request, data, || {
        let state = unsafe { state(data) }?;
        let Some(context) = (unsafe { context(request, data) })? else {
            return Ok(BODY_CONTINUE);
        };
        let needs_headers = {
            let context = context.try_borrow().map_err(|_| ())?;
            if context.failed {
                return Err(());
            }
            if context.terminal
                || context.gate_rejected
                || context.response_done
                || context
                    .engine
                    .configuration()
                    .body_policy()
                    .response_body_mode
                    == BodyMode::None
            {
                return Ok(BODY_CONTINUE);
            }
            !context.response_started
        };
        // Proxy entity ranges may precede normal response-start dispatch.
        // Its already-parsed headers must reach Core before these lent bytes.
        if needs_headers {
            let result = unsafe { begin_response(request, data) }?;
            if result != GO {
                return Ok(BODY_ABORT);
            }
            if !context.try_borrow().map_err(|_| ())?.response_started {
                return Err(());
            }
        }
        if context.try_borrow().map_err(|_| ())?.response_done {
            return if length == 0 && stream_offset == 0 && matches!(eos, 0 | 1) {
                Ok(BODY_CONTINUE)
            } else {
                Err(())
            };
        }
        {
            let mut context = context.try_borrow_mut().map_err(|_| ())?;
            if !matches!(eos, 0 | 1)
                || stream_offset < 0
                || stream_offset != context.response_offset
                || length > isize::MAX as usize
                || (length != 0 && bytes.is_null())
            {
                return Err(());
            }
            let next = stream_offset
                .checked_add(i64::try_from(length).map_err(|_| ())?)
                .ok_or(())?;
            unsafe { synchronize_commit(request, &mut context) }?;
            if length != 0 {
                // SAFETY: this ABI-2 callback lends exactly this live entity
                // range until return; Core consumes it synchronously.
                let bytes = unsafe { slice::from_raw_parts(bytes, length) };
                context
                    .session
                    .with_transaction_mut(|tx| tx.append_response_body_chunk(bytes))
                    .map_err(|_| ())?;
            }
            context.response_offset = next;
            if eos != 0 {
                let Context {
                    session, decision, ..
                } = &mut *context;
                session
                    .with_transaction_mut(|tx| tx.finish_response_body(decision))
                    .map_err(|_| ())?;
                context.response_done = true;
            }
        }
        if eos == 0 {
            return Ok(BODY_CONTINUE);
        }
        let result = unsafe { apply_decision(request, &state, &context) }?;
        Ok(if result == GO {
            BODY_CONTINUE
        } else {
            BODY_ABORT
        })
    })
}

unsafe extern "C" fn response_abort(
    request: *mut ffi::request_st,
    reason: ffi::plugin_response_abort_reason,
    data: *mut c_void,
) -> ffi::plugin_body_hook_result {
    guarded_body(request, data, || {
        let _state = unsafe { state(data) }?;
        let Some(context) = (unsafe { context(request, data) })? else {
            return Ok(BODY_CONTINUE);
        };
        if reason != ffi::plugin_response_abort_reason_PLUGIN_RESPONSE_ABORT_UPSTREAM_EOF {
            return Err(());
        }
        if known_empty_entity(unsafe { request.as_ref() }.ok_or(())?) {
            // The final header parser has established an empty entity. This
            // EOF cannot truncate HEAD representation bytes or a 204/304 body.
            return Ok(if unsafe { begin_response(request, data) }? == GO {
                BODY_CONTINUE
            } else {
                BODY_ABORT
            });
        }
        let mut context = context.try_borrow_mut().map_err(|_| ())?;
        if context.failed || context.terminal || context.response_done {
            return Ok(BODY_CONTINUE);
        }
        context
            .session
            .with_transaction_mut(|tx| tx.cancel(true))
            .map_err(|_| ())?;
        context.failed = true;
        context.terminal = true;
        // This is a typed actual upstream abort, never normal response EOS.
        Ok(BODY_ERROR)
    })
}

#[cfg(not(feature = "native-rust-host-abi2"))]
unsafe extern "C" fn request_reset(
    request: *mut ffi::request_st,
    data: *mut c_void,
) -> ffi::handler_t {
    // Reset owns exactly one Box; remove the host slot before any destructor
    // runs. Other synchronous callbacks retain their own safe Rc if reentered.
    match catch_unwind(AssertUnwindSafe(|| -> Result<(), ()> {
        let _state = unsafe { state(data) }?;
        let slot = unsafe { slot(request, data) }?;
        let pointer = unsafe { ptr::replace(slot, ptr::null_mut()) }.cast::<ContextSlot>();
        if pointer.is_null() {
            return Ok(());
        }
        // SAFETY: begin_request allocated this exact Box; the cleared native
        // slot and this owning local value prevent duplicate destruction.
        let context = unsafe { Box::from_raw(pointer) };
        let mut context = context.try_borrow_mut().map_err(|_| ())?;
        if context.gate_rejected {
            return context
                .session
                .with_transaction_mut(|tx| tx.finish_host_rejected_request_body())
                .map_err(|_| ());
        }
        if !context.terminal
            && context.response_started
            && !context.response_done
            && context
                .engine
                .configuration()
                .body_policy()
                .response_body_mode
                == BodyMode::None
        {
            unsafe { synchronize_commit(request, &mut context) }?;
            context
                .session
                .with_transaction_mut(|tx| tx.finish_unobserved_response_body())
                .map_err(|_| ())?;
            context.response_done = true;
        }
        if context.terminal || context.response_done {
            context
                .session
                .with_transaction_mut(|tx| tx.finish())
                .map_err(|_| ())
        } else {
            // HostSession records an unknown connector failure on unfinished
            // drop. Reset neither invents client failure nor synthesizes EOS.
            Err(())
        }
    })) {
        Ok(Ok(())) => GO,
        _ => ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::{commitment, ffi, known_empty_entity};

    #[test]
    fn empty_entity_requires_complete_final_headers_and_a_bodyless_method_or_status() {
        let mut native = ffi::request_st {
            http_method: ffi::http_method_t_HTTP_METHOD_HEAD,
            http_status: 200,
            ..ffi::request_st::default()
        };
        assert!(!known_empty_entity(&native));
        native.resp_body_started = 1;
        assert!(known_empty_entity(&native));
        native.http_status = 100;
        assert!(!known_empty_entity(&native));
        native.http_status = 200;
        native.http_method = ffi::http_method_t_HTTP_METHOD_GET;
        assert!(!known_empty_entity(&native));
        for status in [204, 304] {
            native.http_status = status;
            assert!(known_empty_entity(&native));
        }
        native.resp_body_started = 0;
        assert!(!known_empty_entity(&native));
    }

    #[test]
    fn informational_or_previous_response_bytes_do_not_commit_the_final_response() {
        assert_eq!(commitment(537, 537, 0, 0), Ok((false, false)));
        assert_eq!(commitment(537, 537, 0, 100), Ok((false, false)));
        assert_eq!(commitment(538, 537, 0, 100), Ok((true, false)));
        assert_eq!(commitment(637, 537, 0, 100), Ok((true, false)));
        assert_eq!(commitment(638, 537, 0, 100), Ok((true, true)));
    }

    #[test]
    fn pending_informational_suffix_precedes_final_headers_and_entity() {
        assert_eq!(commitment(20, 0, 20, 120), Ok((false, false)));
        assert_eq!(commitment(21, 0, 20, 120), Ok((true, false)));
        assert_eq!(commitment(120, 0, 20, 120), Ok((true, false)));
        assert_eq!(commitment(121, 0, 20, 120), Ok((true, true)));
        assert!(commitment(0, 1, 0, 100).is_err());
        assert!(commitment(21, 0, 20, 19).is_err());
    }
}
