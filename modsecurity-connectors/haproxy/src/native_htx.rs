// SPDX-License-Identifier: Apache-2.0
//! Native HAProxy response-companion filter. All engine/protocol ownership is
//! in Core and the Rust SPOP backend; this host module only observes HTX and
//! performs the host operation before confirming its outcome.

mod buffer;
#[cfg(feature = "native-engine")]
mod direct;
#[cfg(feature = "native-engine")]
mod host;
mod peer;

#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::all
)]
mod ffi {
    // Generated from the selected HAProxy export headers. Their original
    // LGPL-2.1-only / MIT notices remain with the selected source SDK.
    include!(concat!(env!("OUT_DIR"), "/haproxy.rs"));
}

use buffer::View;
use modsecurity_core::{
    decision_action::DecisionAction,
    request::Bytes,
    response::Response,
    runtime::response_companion_protocol::{CancelCause, SOCKET_SIZE},
};
use peer::{Action, Peer};
use std::{
    ffi::{c_char, c_int, c_void},
    fs,
    mem::{offset_of, size_of},
    os::unix::fs::MetadataExt,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Component, Path},
    ptr,
    sync::{Arc, Once},
};
use zeroize::Zeroizing;

struct Config {
    socket: String,
    timeout_ms: u64,
    uid: u32,
    gid: u32,
}

enum Configuration {
    Companion(Arc<Config>),
    #[cfg(feature = "native-engine")]
    Direct(Arc<direct::Config>),
}

enum StreamContext {
    Companion(Context),
    #[cfg(feature = "native-engine")]
    Direct(direct::Context),
}

#[cfg(feature = "native-engine")]
thread_local! {
    // Native handles are retained only on the admitted owner thread. The
    // global host configuration contains safe owned values, never this Rc.
    static DIRECT_ENGINES: std::cell::RefCell<std::collections::BTreeMap<usize, crate::direct_engine::DirectEngine>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

impl Config {
    fn parse(options: &[(&str, &str)]) -> Result<Self, &'static [u8]> {
        let mut socket = None;
        let mut uid = None;
        let mut gid = None;
        let mut timeout_ms = None;
        let mut mode = None;
        for &(name, value) in options {
            if matches!(
                name,
                "response-companion-uid"
                    | "response-companion-gid"
                    | "response-companion-timeout-ms"
            ) && (value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(b"modsecurity-htx: invalid unsigned numeric option\0");
            }
            match name {
                "response-companion-socket" if socket.is_none() => socket = Some(value),
                "response-companion-uid" if uid.is_none() => uid = value.parse::<u32>().ok(),
                "response-companion-gid" if gid.is_none() => gid = value.parse::<u32>().ok(),
                "response-companion-timeout-ms" if timeout_ms.is_none() => {
                    timeout_ms = value.parse::<u64>().ok()
                }
                "phase4-mode" if mode.is_none() => mode = Some(value),
                _ => return Err(b"modsecurity-htx: unsupported or duplicate Rust filter option\0"),
            }
            if (name.ends_with("-uid") && uid.is_none())
                || (name.ends_with("-gid") && gid.is_none())
                || (name.ends_with("-timeout-ms") && timeout_ms.is_none())
            {
                return Err(b"modsecurity-htx: invalid unsigned numeric option\0");
            }
        }
        if !matches!(mode, None | Some("off" | "safe")) {
            return Err(b"modsecurity-htx: this companion profile cannot enforce Strict\0");
        }
        let timeout_ms = timeout_ms.unwrap_or(5000);
        let socket =
            socket.ok_or(b"modsecurity-htx: response companion socket is required\0".as_slice())?;
        let path = Path::new(socket);
        if !path.is_absolute()
            || socket.len() >= SOCKET_SIZE
            || socket.bytes().any(|b| b <= 32 || b == 127)
            || path
                .components()
                .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
            || !(1..=300_000).contains(&timeout_ms)
        {
            return Err(b"modsecurity-htx: invalid private socket or timeout\0");
        }
        Ok(Self {
            socket: socket.to_owned(),
            timeout_ms,
            uid: uid.ok_or(b"modsecurity-htx: response companion UID is required\0".as_slice())?,
            gid: gid.ok_or(b"modsecurity-htx: response companion GID is required\0".as_slice())?,
        })
    }

    fn check(&self) -> bool {
        let Some(parent) = Path::new(&self.socket).parent() else {
            return false;
        };
        let mut current = std::path::PathBuf::new();
        for component in parent.components() {
            current.push(component);
            let Ok(metadata) = fs::symlink_metadata(&current) else {
                return false;
            };
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return false;
            }
        }
        fs::symlink_metadata(parent).is_ok_and(|m| m.uid() == self.uid && m.mode() & 0o777 == 0o700)
    }
}

struct Context {
    config: Arc<Config>,
    peer: Option<Peer>,
    disabled: bool,
    request_http1: bool,
    failed: bool,
    status: u16,
}

impl Context {
    fn before_final_response(&self) -> bool {
        !self.disabled && !self.failed && self.status == 0 && self.peer.is_none()
    }
}

fn guarded<T>(fallback: T, call: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(call)).unwrap_or(fallback)
}

// Every pointer below is an argument supplied by HAProxy for its current
// callback. No reference is kept across a host operation that can reenter or
// destroy a stream. The only persisted pointer is HAProxy's owned Box slot.
unsafe fn context<'a>(filter: *mut ffi::filter) -> Option<&'a mut Context> {
    let filter = unsafe { filter.as_mut() }?;
    match unsafe { filter.ctx.cast::<StreamContext>().as_mut() }? {
        StreamContext::Companion(context) => Some(context),
        #[cfg(feature = "native-engine")]
        StreamContext::Direct(_) => None,
    }
}

#[cfg(feature = "native-engine")]
unsafe fn is_direct(filter: *mut ffi::filter) -> bool {
    let Some(filter) = (unsafe { filter.as_ref() }) else {
        return false;
    };
    matches!(
        unsafe { filter.ctx.cast::<StreamContext>().as_ref() },
        Some(StreamContext::Direct(_))
    )
}

#[cfg(feature = "native-engine")]
unsafe fn direct_context<'a>(filter: *mut ffi::filter) -> Option<&'a mut direct::Context> {
    let filter = unsafe { filter.as_mut() }?;
    match unsafe { filter.ctx.cast::<StreamContext>().as_mut() }? {
        StreamContext::Direct(context) => Some(context),
        StreamContext::Companion(_) => None,
    }
}

unsafe fn argument<'a>(args: *mut *mut c_char, index: usize) -> Result<&'a str, ()> {
    if args.is_null() || index > 256 {
        return Err(());
    }
    let value = unsafe { *args.add(index) };
    if value.is_null() {
        return Ok("");
    }
    let length = unsafe { libc::strnlen(value, 4097) };
    if length > 4096 {
        return Err(());
    }
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(value.cast::<u8>(), length) })
        .map_err(|_| ())
}

unsafe extern "C" fn parse(
    args: *mut *mut c_char,
    current: *mut c_int,
    _proxy: *mut ffi::proxy,
    config: *mut ffi::flt_conf,
    error: *mut *mut c_char,
    private: *mut c_void,
) -> c_int {
    guarded(-1, || {
        let parsed = (|| {
            if current.is_null() || config.is_null() || private.is_null() {
                return Err(b"modsecurity-htx: invalid callback arguments\0".as_slice());
            }
            let start = usize::try_from(unsafe { *current })
                .map_err(|_| b"modsecurity-htx: invalid argument index\0".as_slice())?;
            let mut index = start + 1;
            let mut options = Vec::new();
            loop {
                let name = unsafe { argument(args, index) }
                    .map_err(|_| b"modsecurity-htx: invalid option\0".as_slice())?;
                if name.is_empty() {
                    break;
                }
                let value = unsafe { argument(args, index + 1) }
                    .map_err(|_| b"modsecurity-htx: invalid value\0".as_slice())?;
                if value.is_empty() {
                    return Err(b"modsecurity-htx: option requires a value\0".as_slice());
                }
                options.push((name, value));
                index += 2;
            }
            let configuration = if options.iter().any(|(name, _)| *name == "rules-file") {
                #[cfg(feature = "native-engine")]
                {
                    Configuration::Direct(Arc::new(direct::Config::parse(&options)?))
                }
                #[cfg(not(feature = "native-engine"))]
                {
                    return Err(b"modsecurity-htx: direct engine support is not built\0".as_slice());
                }
            } else {
                Configuration::Companion(Arc::new(Config::parse(&options)?))
            };
            let owned = Box::new(configuration);
            // Publication happens only after complete validation/allocation.
            unsafe {
                (*config).id = c"modsecurity-rust-htx".as_ptr();
                (*config).ops = private.cast::<ffi::flt_ops>();
                (*config).flags |= ffi::FLT_CFG_FL_HTX;
                (*config).conf = Box::into_raw(owned).cast();
                *current = index as c_int;
            }
            Ok(())
        })();
        match parsed {
            Ok(()) => 0,
            Err(message) => {
                if !error.is_null() {
                    unsafe { *error = libc::strdup(message.as_ptr().cast()) };
                }
                -1
            }
        }
    })
}

unsafe extern "C" fn check(_proxy: *mut ffi::proxy, config: *mut ffi::flt_conf) -> c_int {
    guarded(1, || {
        let Some(config) = (unsafe { config.as_ref() }) else {
            return 1;
        };
        let Some(config) = (unsafe { config.conf.cast::<Configuration>().as_ref() }) else {
            return 1;
        };
        match config {
            Configuration::Companion(config) => i32::from(!config.check()),
            #[cfg(feature = "native-engine")]
            Configuration::Direct(_) => i32::from(!host::single_thread()),
        }
    })
}

unsafe extern "C" fn init(proxy: *mut ffi::proxy, config: *mut ffi::flt_conf) -> c_int {
    guarded(-1, || {
        if unsafe { check(proxy, config) } != 0 {
            return -1;
        }
        #[cfg(feature = "native-engine")]
        {
            let Some(configuration) = (unsafe { (*config).conf.cast::<Configuration>().as_ref() })
            else {
                return -1;
            };
            if let Configuration::Direct(configuration) = configuration {
                let key = config as usize;
                if DIRECT_ENGINES.with(|slot| slot.borrow().contains_key(&key)) {
                    return 0;
                }
                let Ok(engine) =
                    crate::direct_engine::DirectEngine::prepare(configuration.runtime.clone())
                else {
                    return -1;
                };
                DIRECT_ENGINES.with(|slot| slot.borrow_mut().insert(key, engine));
            }
        }
        0
    })
}

unsafe extern "C" fn deinit(_proxy: *mut ffi::proxy, config: *mut ffi::flt_conf) {
    guarded((), || {
        if let Some(config) = unsafe { config.as_mut() } {
            let pointer = std::mem::replace(&mut config.conf, ptr::null_mut());
            #[cfg(feature = "native-engine")]
            DIRECT_ENGINES.with(|slot| {
                slot.borrow_mut()
                    .remove(&(config as *mut ffi::flt_conf as usize));
            });
            if !pointer.is_null() {
                drop(unsafe { Box::from_raw(pointer.cast::<Configuration>()) });
            }
        }
    });
}

unsafe extern "C" fn attach(_stream: *mut ffi::stream, filter: *mut ffi::filter) -> c_int {
    guarded(-1, || {
        let Some(filter) = (unsafe { filter.as_mut() }) else {
            return -1;
        };
        let Some(config) = (unsafe { filter.config.as_ref() }) else {
            return -1;
        };
        let Some(configuration) = (unsafe { config.conf.cast::<Configuration>().as_ref() }) else {
            return -1;
        };
        if !filter.ctx.is_null() {
            return -1;
        }
        let context = match configuration {
            Configuration::Companion(config) => StreamContext::Companion(Context {
                config: Arc::clone(config),
                peer: None,
                disabled: false,
                request_http1: false,
                failed: false,
                status: 0,
            }),
            #[cfg(feature = "native-engine")]
            Configuration::Direct(config) => {
                if !host::single_thread() {
                    return -1;
                }
                let Some(engine) = DIRECT_ENGINES
                    .with(|slot| slot.borrow().get(&(filter.config as usize)).cloned())
                else {
                    return -1;
                };
                StreamContext::Direct(direct::Context::new(Arc::clone(config), engine))
            }
        };
        filter.ctx = Box::into_raw(Box::new(context)).cast();
        1
    })
}

unsafe fn response_handle(stream: *mut ffi::stream) -> Result<Zeroizing<String>, ()> {
    if stream.is_null() {
        return Err(());
    }
    let name = c"txn.modsec.response_handle";
    let mut sample = ffi::sample {
        strm: stream,
        sess: unsafe { (*stream).sess },
        opt: ffi::SMP_OPT_DIR_REQ | ffi::SMP_OPT_FINAL,
        ..ffi::sample::default()
    };
    if unsafe {
        ffi::vars_get_by_name(
            name.as_ptr(),
            name.to_bytes().len(),
            &mut sample,
            ptr::null(),
        )
    } == 0
        || sample.data.type_ != ffi::SMP_T_STR as i32
    {
        return Err(());
    }
    let text = unsafe { sample.data.u.str_ };
    if text.data != 64 || text.area.is_null() {
        return Err(());
    }
    let bytes = unsafe { std::slice::from_raw_parts(text.area.cast::<u8>(), 64) };
    if !bytes
        .iter()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
    {
        return Err(());
    }
    Ok(Zeroizing::new(
        std::str::from_utf8(bytes).map_err(|_| ())?.to_owned(),
    ))
}

unsafe fn cause(stream: *mut ffi::stream) -> CancelCause {
    if stream.is_null() {
        return CancelCause::ConnectorError;
    }
    let front = unsafe { (*stream).scf.as_ref() };
    let back = unsafe { (*stream).scb.as_ref() };
    if front.is_some_and(|s| s.flags & ffi::sc_flags_SC_FL_ERROR != 0) {
        CancelCause::ClientCancel
    } else if back.is_some_and(|s| s.flags & ffi::sc_flags_SC_FL_ERROR != 0) {
        CancelCause::UpstreamDisconnect
    } else if unsafe { (*stream).req.flags | (*stream).res.flags }
        & (ffi::CF_READ_TIMEOUT | ffi::CF_WRITE_TIMEOUT)
        != 0
    {
        CancelCause::EngineTimeout
    } else {
        CancelCause::ConnectorError
    }
}

unsafe fn cancel_context(stream: *mut ffi::stream, filter: *mut ffi::filter, discover: bool) {
    let peer = {
        let Some(ctx) = (unsafe { context(filter) }) else {
            return;
        };
        if ctx.disabled {
            return;
        }
        ctx.disabled = true;
        ctx.peer.take().or_else(|| {
            if !discover {
                return None;
            }
            let handle = unsafe { response_handle(stream) }.ok()?;
            Peer::claim(&ctx.config, &handle).ok()
        })
    };
    if let Some(mut peer) = peer {
        peer.cancel(unsafe { cause(stream) });
    }
}

unsafe extern "C" fn detach(stream: *mut ffi::stream, filter: *mut ffi::filter) {
    guarded((), || {
        #[cfg(feature = "native-engine")]
        let direct = unsafe { is_direct(filter) };
        #[cfg(not(feature = "native-engine"))]
        let direct = false;
        if direct {
            #[cfg(feature = "native-engine")]
            unsafe {
                direct_cancel(stream, filter)
            };
        } else {
            unsafe { cancel_context(stream, filter, true) };
        }
        if let Some(filter) = unsafe { filter.as_mut() } {
            let pointer = std::mem::replace(&mut filter.ctx, ptr::null_mut());
            if !pointer.is_null() {
                drop(unsafe { Box::from_raw(pointer.cast::<StreamContext>()) });
            }
        }
    });
}

/// No context or HTX references may be live at this host reentry boundary.
unsafe fn deny(stream: *mut ffi::stream, status: u16) -> bool {
    if stream.is_null() || unsafe { (*stream).txn.is_null() } {
        return false;
    }
    unsafe {
        (*(*stream).txn).status = status as i16;
        ffi::http_set_term_flags(stream);
        let message = ffi::http_error_message(stream);
        ffi::http_reply_and_close(stream, status as i16, message);
    }
    true
}

unsafe fn redirect(stream: *mut ffi::stream, status: u16, location: &[u8]) -> bool {
    if stream.is_null() || unsafe { (*stream).txn.is_null() } {
        return false;
    }
    if location.is_empty() || location.contains(&0) {
        return false;
    }
    let mut location = Zeroizing::new(location.to_vec());
    let length = location.len();
    location.push(0);
    let mut rule = ffi::redirect_rule {
        type_: ffi::REDIRECT_TYPE_LOCATION as i32,
        code: i32::from(status),
        rdr_len: length as i32,
        rdr_str: location.as_mut_ptr().cast(),
        ..ffi::redirect_rule::default()
    };
    unsafe { ffi::http_apply_redirect_rule(&mut rule, stream, (*stream).txn) == 1 }
}

/// Stop the owned HTTP/1 stream and erase only its remaining response queue.
/// This operation does not attest a TCP RST or bytes already sent to a client.
unsafe fn stop(stream: *mut ffi::stream) -> bool {
    if stream.is_null() {
        return false;
    }
    let front = unsafe { (*stream).scf };
    let Some(front_ref) = (unsafe { front.as_ref() }) else {
        return false;
    };
    let Some(ops) = (unsafe { front_ref.app_ops.as_ref() }) else {
        return false;
    };
    let (Some(abort), Some(shutdown)) = (ops.abort, ops.shutdown) else {
        return false;
    };
    unsafe {
        let response = ptr::addr_of_mut!((*stream).res);
        (*response).output = 0;
        (*response).to_forward = 0;
        (*response).buf.data = 0;
        (*response).buf.head = 0;
        ffi::stream_abort(stream);
        (*front).flags |= ffi::sc_flags_SC_FL_NOLINGER;
        abort(front);
        shutdown(front);
        ffi::stream_shutdown_self(stream, ffi::SF_ERR_KILLED as i32);
    }
    true
}

unsafe fn terminal(stream: *mut ffi::stream, mut peer: Peer, action: Action) -> c_int {
    let (applied, kind, status, aborted) = match action {
        Action::Deny(status) => (
            unsafe { deny(stream, status) },
            DecisionAction::Deny,
            status,
            false,
        ),
        Action::Redirect(status, location) => (
            unsafe { redirect(stream, status, &location) },
            DecisionAction::Redirect,
            status,
            false,
        ),
        Action::Stop => (
            unsafe { stop(stream) },
            DecisionAction::AbortConnection,
            0,
            true,
        ),
        _ => return -1,
    };
    if applied && peer.outcome(kind, status, aborted) {
        let _ = peer.release();
    }
    // Header replies return the native stop-analyzing value; payload/EOS
    // callers return -1 separately to prevent stale-offset forwarding.
    if applied {
        0
    } else {
        unsafe { stop(stream) };
        -1
    }
}

#[cfg(feature = "native-engine")]
unsafe fn direct_cancel(stream: *mut ffi::stream, filter: *mut ffi::filter) {
    let cause = unsafe { cause(stream) };
    if let Some(context) = unsafe { direct_context(filter) } {
        context.cancel(cause);
    }
}

#[cfg(feature = "native-engine")]
unsafe fn direct_failure(stream: *mut ffi::stream, filter: *mut ffi::filter) -> c_int {
    let (mut session, committed) = {
        let Some(context) = (unsafe { direct_context(filter) }) else {
            return -1;
        };
        context.failure()
    };
    // The original owner is outside the context before this reentry point.
    let applied = if committed {
        unsafe { stop(stream) }
    } else {
        unsafe { deny(stream, 500) }
    };
    if let Some(session) = session.as_mut() {
        if applied {
            let _ = session.with_transaction_mut(|transaction| {
                transaction.record_failure_host_action(if committed { 0 } else { 500 }, committed)
            });
        }
        let _ = session.with_transaction_mut(|transaction| transaction.finish());
    }
    if committed {
        -1
    } else {
        0
    }
}

#[cfg(feature = "native-engine")]
unsafe fn direct_terminal(stream: *mut ffi::stream, terminal: direct::Terminal) -> c_int {
    let continuing = matches!(terminal.action, Action::Continue | Action::LogOnly);
    let stopping = matches!(terminal.action, Action::Stop);
    let applied = match &terminal.action {
        Action::Continue | Action::LogOnly => true,
        Action::Deny(status) => unsafe { deny(stream, *status) },
        Action::Redirect(status, location) => unsafe { redirect(stream, *status, location) },
        Action::Stop => unsafe { stop(stream) },
    };
    let acknowledged = terminal.finish(applied);
    if !applied || (continuing && !acknowledged) {
        unsafe { stop(stream) };
        return -1;
    }
    if stopping {
        -1
    } else if continuing {
        1
    } else {
        0
    }
}

#[cfg(feature = "native-engine")]
unsafe fn register_direct_data(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    response: bool,
) -> Result<(), ()> {
    let flag = if response {
        ffi::FLT_FL_IS_RSP_DATA_FILTER
    } else {
        ffi::FLT_FL_IS_REQ_DATA_FILTER
    } as u16;
    if stream.is_null() || filter.is_null() {
        return Err(());
    }
    unsafe {
        if (*filter).flags & flag == 0 {
            if response {
                (*stream).strm_flt.nb_rsp_data_filters = (*stream)
                    .strm_flt
                    .nb_rsp_data_filters
                    .checked_add(1)
                    .ok_or(())?;
            } else {
                (*stream).strm_flt.nb_req_data_filters = (*stream)
                    .strm_flt
                    .nb_req_data_filters
                    .checked_add(1)
                    .ok_or(())?;
            }
            (*filter).flags |= flag;
        }
    }
    Ok(())
}

#[cfg(feature = "native-engine")]
unsafe fn direct_headers(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    message: *mut ffi::http_msg,
) -> c_int {
    let work = (|| -> Result<Option<direct::Terminal>, ()> {
        let context = unsafe { direct_context(filter) }.ok_or(())?;
        if context.disabled {
            return Ok(None);
        }
        let message = unsafe { message.as_ref() }.ok_or(())?;
        let channel = unsafe { message.chn.as_ref() }.ok_or(())?;
        let response = channel.flags & ffi::CF_ISRESP != 0;
        let view = unsafe { View::from_message(message) }?;
        let terminal = if response {
            let head = view.response_head()?;
            if (100..200).contains(&head.status) && head.status != 101 {
                return Ok(None);
            }
            if head.status == 101 {
                return Err(());
            }
            context.response_headers(&Response {
                status: i32::from(head.status),
                http_version: Some(head.version),
                headers: &head.headers,
                body: Bytes::EMPTY,
            })?
        } else {
            let head = view.request_head()?;
            let version = match head.version {
                b"HTTP/1.0" => b"1.0".as_slice(),
                b"HTTP/1.1" => b"1.1".as_slice(),
                _ => return Err(()),
            };
            let client = unsafe { host::endpoint(stream, true) }?;
            let server = unsafe { host::endpoint(stream, false) }?;
            let identity = format!("haproxy-htx-{}", unsafe { (*stream).uniq_id });
            let hostname = head
                .headers
                .iter()
                .find(|header| header.name.eq_ignore_ascii_case(b"host"))
                .and_then(|header| header.value);
            let request = modsecurity_core::request::Request {
                method: Some(head.method),
                uri: Some(head.uri),
                http_version: Some(version),
                hostname,
                client: modsecurity_core::request::Endpoint {
                    address: Some(&client.address),
                    port: i32::from(client.port),
                },
                server: modsecurity_core::request::Endpoint {
                    address: Some(&server.address),
                    port: i32::from(server.port),
                },
                headers: &head.headers,
                body: Bytes::EMPTY,
            };
            context.request_headers(&request, &identity)?
        };
        if terminal.is_none() {
            unsafe { register_direct_data(stream, filter, response) }?;
        }
        Ok(terminal)
    })();
    match work {
        Ok(None) => 1,
        Ok(Some(terminal)) => unsafe { direct_terminal(stream, terminal) },
        Err(()) => unsafe { direct_failure(stream, filter) },
    }
}

#[cfg(feature = "native-engine")]
unsafe fn direct_payload(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    message: *mut ffi::http_msg,
    offset: u32,
    length: u32,
) -> c_int {
    if length == 0 {
        return 0;
    }
    let work = (|| -> Result<(), ()> {
        let context = unsafe { direct_context(filter) }.ok_or(())?;
        let message = unsafe { message.as_ref() }.ok_or(())?;
        let response = unsafe { message.chn.as_ref() }.ok_or(())?.flags & ffi::CF_ISRESP != 0;
        let view = unsafe { View::from_message(message) }?;
        view.payload(offset, length, |data| {
            if response {
                context.response_body(data)
            } else {
                context.request_body(data)
            }
        })
    })();
    if work.is_ok() {
        i32::try_from(length).unwrap_or(-1)
    } else {
        unsafe { direct_failure(stream, filter) };
        -1
    }
}

#[cfg(feature = "native-engine")]
unsafe fn direct_end(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    message: *mut ffi::http_msg,
) -> c_int {
    let work = (|| -> Result<Option<direct::Terminal>, ()> {
        let context = unsafe { direct_context(filter) }.ok_or(())?;
        if context.disabled {
            return Ok(None);
        }
        let message = unsafe { message.as_ref() }.ok_or(())?;
        let response = unsafe { message.chn.as_ref() }.ok_or(())?.flags & ffi::CF_ISRESP != 0;
        if response {
            context.response_end().map(Some)
        } else {
            context.request_end()
        }
    })();
    match work {
        Ok(None) => 1,
        Ok(Some(terminal)) => unsafe { direct_terminal(stream, terminal) },
        Err(()) => unsafe { direct_failure(stream, filter) },
    }
}

unsafe extern "C" fn headers(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    message: *mut ffi::http_msg,
) -> c_int {
    guarded(-1, || {
        #[cfg(feature = "native-engine")]
        if unsafe { is_direct(filter) } {
            return unsafe { direct_headers(stream, filter, message) };
        }
        let work = (|| -> Result<Option<(Peer, Action)>, ()> {
            let ctx = unsafe { context(filter) }.ok_or(())?;
            if ctx.failed {
                return Err(());
            }
            if ctx.disabled {
                return Ok(None);
            }
            let message = unsafe { message.as_ref() }.ok_or(())?;
            let channel = unsafe { message.chn.as_ref() }.ok_or(())?;
            let view = unsafe { View::from_message(message) }?;
            if channel.flags & ffi::CF_ISRESP == 0 {
                ctx.request_http1 = view.request_is_http1()?;
                return if ctx.request_http1 { Ok(None) } else { Err(()) };
            }
            if !ctx.request_http1 || ctx.peer.is_some() {
                return Err(());
            }
            let head = view.response_head()?;
            if (100..200).contains(&head.status) && head.status != 101 {
                return Ok(None);
            }
            if head.status == 101 {
                return Err(());
            }
            let handle = unsafe { response_handle(stream) }?;
            let mut peer = Peer::claim(&ctx.config, &handle)?;
            let action = peer.headers(&Response {
                status: i32::from(head.status),
                http_version: Some(head.version),
                headers: &head.headers,
                body: Bytes::EMPTY,
            })?;
            ctx.status = head.status;
            match action {
                Action::Continue | Action::LogOnly => {
                    ctx.peer = Some(peer);
                    // This is the matched native register_data_filter API's
                    // guarded flag/counter update, performed once per stream.
                    unsafe {
                        if (*filter).flags & ffi::FLT_FL_IS_RSP_DATA_FILTER as u16 == 0 {
                            (*stream).strm_flt.nb_rsp_data_filters = (*stream)
                                .strm_flt
                                .nb_rsp_data_filters
                                .checked_add(1)
                                .ok_or(())?;
                            (*filter).flags |= ffi::FLT_FL_IS_RSP_DATA_FILTER as u16;
                        }
                    }
                    Ok(None)
                }
                action => {
                    ctx.disabled = true;
                    Ok(Some((peer, action)))
                }
            }
        })();
        match work {
            Ok(None) => 1,
            Ok(Some((peer, action))) => unsafe { terminal(stream, peer, action) },
            Err(()) => {
                unsafe {
                    cancel_context(stream, filter, true);
                    deny(stream, 500);
                }
                0
            }
        }
    })
}

unsafe extern "C" fn payload(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    message: *mut ffi::http_msg,
    offset: u32,
    length: u32,
) -> c_int {
    guarded(-1, || {
        #[cfg(feature = "native-engine")]
        if unsafe { is_direct(filter) } {
            return unsafe { direct_payload(stream, filter, message, offset, length) };
        }
        // HAProxy invokes data filters with zero bytes while an upstream
        // response is still open. Its HTX buffer may then be entirely empty.
        // There is no payload to inspect, consume or commit in that callback.
        if length == 0 {
            return 0;
        }
        let ok = (|| -> Result<(), ()> {
            let ctx = unsafe { context(filter) }.ok_or(())?;
            if ctx.disabled {
                return Err(());
            }
            let message = unsafe { message.as_ref() }.ok_or(())?;
            let peer = ctx.peer.as_mut().ok_or(())?;
            let view = unsafe { View::from_message(message) }?;
            view.payload(offset, length, |data| peer.body(data))
        })();
        if ok.is_ok() {
            i32::try_from(length).unwrap_or(-1)
        } else {
            unsafe {
                cancel_context(stream, filter, false);
                stop(stream);
            }
            -1
        }
    })
}

unsafe extern "C" fn end(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    message: *mut ffi::http_msg,
) -> c_int {
    guarded(-1, || {
        #[cfg(feature = "native-engine")]
        if unsafe { is_direct(filter) } {
            return unsafe { direct_end(stream, filter, message) };
        }
        let Some(message) = (unsafe { message.as_ref() }) else {
            return -1;
        };
        let Some(channel) = (unsafe { message.chn.as_ref() }) else {
            return -1;
        };
        if channel.flags & ffi::CF_ISRESP == 0 {
            return 1;
        }
        let (peer, status) = {
            let Some(ctx) = (unsafe { context(filter) }) else {
                return -1;
            };
            if ctx.disabled {
                return 1;
            }
            ctx.disabled = true;
            (ctx.peer.take(), ctx.status)
        };
        let Some(mut peer) = peer else {
            unsafe { stop(stream) };
            return -1;
        };
        match peer.end() {
            Ok(Action::Continue) => {
                if peer.release() {
                    1
                } else {
                    unsafe { stop(stream) };
                    -1
                }
            }
            Ok(Action::LogOnly) => {
                if peer.outcome(DecisionAction::LogOnly, status, false) && peer.release() {
                    1
                } else {
                    unsafe { stop(stream) };
                    -1
                }
            }
            Ok(action) => {
                unsafe { terminal(stream, peer, action) };
                -1
            }
            Err(()) => {
                unsafe { stop(stream) };
                -1
            }
        }
    })
}

unsafe extern "C" fn reset(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    _message: *mut ffi::http_msg,
) {
    guarded((), || {
        #[cfg(feature = "native-engine")]
        if unsafe { is_direct(filter) } {
            if unsafe { direct_context(filter) }
                .is_some_and(|context| context.before_final_response())
            {
                return;
            }
            unsafe { direct_cancel(stream, filter) };
            if let Some(context) = unsafe { direct_context(filter) } {
                context.failed = true;
            }
            return;
        }
        // An informational response or a preheader retry has consumed no
        // native P3 yet. Keep the same original pending request handle. Once
        // final P3 began, a reset cancels the owner and cannot replay P3.
        if unsafe { context(filter) }.is_some_and(|ctx| ctx.before_final_response()) {
            return;
        }
        unsafe { cancel_context(stream, filter, false) };
        if let Some(ctx) = unsafe { context(filter) } {
            ctx.failed = true;
        }
    });
}

unsafe extern "C" fn reply(
    stream: *mut ffi::stream,
    filter: *mut ffi::filter,
    status: i16,
    _message: *const ffi::buffer,
) {
    guarded((), || {
        #[cfg(feature = "native-engine")]
        if unsafe { is_direct(filter) } {
            if (100..200).contains(&status)
                && status != 101
                && unsafe { direct_context(filter) }
                    .is_some_and(|context| context.before_final_response())
            {
                return;
            }
            unsafe { direct_cancel(stream, filter) };
            return;
        }
        if (100..200).contains(&status)
            && status != 101
            && unsafe { context(filter) }.is_some_and(|ctx| ctx.before_final_response())
        {
            return;
        }
        unsafe { cancel_context(stream, filter, true) };
    });
}

#[repr(C)]
struct Keywords {
    header: ffi::flt_kw_list,
    entries: [ffi::flt_kw; 2],
}

/// Native registration entry for host build integrations. Call only during
/// HAProxy initialization, before configuration parsing or worker startup.
/// The linked constructor uses the same idempotent entry.
#[no_mangle]
pub extern "C" fn msconnector_haproxy_htx_register() {
    static REGISTERED: Once = Once::new();
    guarded((), || {
        REGISTERED.call_once(|| {
            // The flexible array's exact position comes from the generated ABI.
            assert_eq!(
                offset_of!(Keywords, entries),
                offset_of!(ffi::flt_kw_list, kw)
            );
            assert_eq!(size_of::<ffi::flt_kw_list>(), offset_of!(Keywords, entries));
            let ops = Box::into_raw(Box::new(ffi::flt_ops {
                init: Some(init),
                check: Some(check),
                deinit: Some(deinit),
                attach: Some(attach),
                detach: Some(detach),
                http_headers: Some(headers),
                http_payload: Some(payload),
                http_end: Some(end),
                http_reset: Some(reset),
                http_reply: Some(reply),
                ..ffi::flt_ops::default()
            }));
            let mut keywords = Box::new(Keywords {
                header: ffi::flt_kw_list {
                    scope: c"modsecurity-rust".as_ptr(),
                    ..ffi::flt_kw_list::default()
                },
                entries: [
                    ffi::flt_kw {
                        kw: c"modsecurity-htx".as_ptr(),
                        parse: Some(parse),
                        private: ops.cast(),
                    },
                    ffi::flt_kw::default(),
                ],
            });
            unsafe { ffi::flt_register_keywords(&mut keywords.header) };
            // HAProxy retains the keyword list and vtable through global deinit.
            let _ = Box::into_raw(keywords);
        })
    });
}

#[cfg(not(test))]
#[used]
#[link_section = ".init_array"]
static REGISTER: extern "C" fn() = msconnector_haproxy_htx_register;

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Vec<(&'static str, &'static str)> {
        vec![
            ("response-companion-socket", "/private/mrc.sock"),
            ("response-companion-uid", "1000"),
            ("response-companion-gid", "1000"),
        ]
    }

    #[test]
    fn refuses_unsupported_direct_engine_and_strict_before_host_start() {
        let mut config = options();
        assert!(Config::parse(&config).is_ok());
        config.push(("rules-file", "/private/rules.conf"));
        assert!(Config::parse(&config).is_err());
        config.pop();
        config.push(("phase4-mode", "strict"));
        assert!(Config::parse(&config).is_err());
    }

    #[test]
    fn requires_explicit_unique_identity_and_bounded_unsigned_timeout() {
        let mut config = options();
        config.push(("response-companion-timeout-ms", "0"));
        assert!(Config::parse(&config).is_err());
        config.pop();
        config.push(("response-companion-uid", "1000"));
        assert!(Config::parse(&config).is_err());
        config.pop();
        config[1].1 = "+1000";
        assert!(Config::parse(&config).is_err());
        config.pop();
        assert!(Config::parse(&config).is_err());
    }

    #[test]
    fn only_a_live_pre_p3_owner_can_survive_an_informational_reset() {
        let mut ctx = Context {
            config: Arc::new(Config::parse(&options()).unwrap()),
            peer: None,
            disabled: false,
            failed: false,
            request_http1: true,
            status: 0,
        };
        assert!(ctx.before_final_response());
        ctx.status = 200;
        assert!(!ctx.before_final_response());
        ctx.status = 0;
        ctx.disabled = true;
        assert!(!ctx.before_final_response());
        ctx.disabled = false;
        ctx.failed = true;
        assert!(!ctx.before_final_response());
    }
}
