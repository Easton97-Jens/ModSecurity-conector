//! Pure-Rust mock backend (`mock` feature).
//!
//! This module mirrors the libmodsecurity C-call surface of the engine
//! backend (`ffi.rs`) with identical names and signatures, so the safe
//! wrappers compile against either backend. It is a test double for
//! environments without the native SDK, not a security-relevant
//! implementation; the per-function documentation lives in `ffi.rs`.
//!
//! Behaviour contract (a documented approximation of the real engine):
//! - return codes follow the real library: transaction calls return `1` on
//!   success; rules calls return the number of rules loaded (`>= 0`) or a
//!   negative code with an error string,
//! - phase calls must follow the transaction order; an out-of-order call
//!   returns `0` (the real library's failure value) instead of crashing,
//! - `msc_rules_add` accepts the mock directive `mock:block:<status>`, which
//!   makes transactions on that rules set report a disruptive intervention
//!   with that status at the request-headers phase,
//! - remote rules and file-backed request bodies are not supported.
#![allow(missing_docs)]

use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_void};

#[allow(non_camel_case_types)]
pub enum ModSecurity_t {}
#[allow(non_camel_case_types)]
pub enum RulesSet_t {}
#[allow(non_camel_case_types)]
pub enum Transaction_t {}

pub type ModSecurityHandle = *mut ModSecurity_t;
pub type RulesSetHandle = *mut RulesSet_t;
pub type TransactionHandle = *mut Transaction_t;
pub type ModSecLogCb = unsafe extern "C" fn(*mut c_void, *const c_void);

/// Same layout as `ModSecurityIntervention_t`; the mock never allocates
/// `url`/`log`, so `msc_intervention_cleanup` has nothing to release.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RawIntervention {
    pub status: c_int,
    pub pause: c_int,
    pub url: *mut c_char,
    pub log: *mut c_char,
    pub disruptive: c_int,
}

impl RawIntervention {
    #[must_use]
    pub const fn cleaned() -> Self {
        Self {
            status: 200,
            pause: 0,
            url: std::ptr::null_mut(),
            log: std::ptr::null_mut(),
            disruptive: 0,
        }
    }
}

const WHO_AM_I: &[u8] = b"ModSecurity mock backend\0";
const ERR_REMOTE: &[u8] = b"mock backend does not support remote rules\0";
const ERR_NULL: &[u8] = b"mock backend received a null argument\0";
const ERR_READ: &[u8] = b"mock backend could not read the rules file\0";
const ERR_SYNTAX: &[u8] = b"mock backend: invalid mock directive\0";

/// Engine state. The mock keeps none, but a real allocation keeps handles
/// distinct and lets `msc_cleanup` free exactly what `msc_init` returned.
struct MockEngine {
    _marker: u8,
}

struct MockRules {
    block_status: Option<i32>,
}

/// Transaction phases in the order the C API requires.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    New,
    Connected,
    Uri,
    RequestHeaders,
    RequestBody,
    ResponseHeaders,
    ResponseBody,
    Logging,
}

struct MockTxn {
    stage: Stage,
    block_status: Option<i32>,
    intervention_status: Option<i32>,
    request_body_len: usize,
    response_body: Vec<u8>,
}

const OK: c_int = 1;
const FAIL: c_int = 0;

/// # Safety
/// `handle` must come from `msc_create_rules_set` and not be cleaned up.
unsafe fn rules_state<'a>(handle: RulesSetHandle) -> &'a mut MockRules {
    // SAFETY: per the function contract.
    unsafe { &mut *handle.cast::<MockRules>() }
}

/// # Safety
/// `handle` must come from `msc_new_transaction*` and not be cleaned up.
unsafe fn txn_state<'a>(handle: TransactionHandle) -> &'a mut MockTxn {
    // SAFETY: per the function contract.
    unsafe { &mut *handle.cast::<MockTxn>() }
}

/// # Safety
/// `ptr` must be null or valid for `len` bytes.
unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if ptr.is_null() {
        return if len == 0 { Some(&[]) } else { None };
    }
    // SAFETY: per the function contract.
    Some(unsafe { std::slice::from_raw_parts(ptr, len) })
}

fn set_error(error: *mut *const c_char, message: &'static [u8]) {
    if !error.is_null() {
        // SAFETY: the wrapper passes a valid out-pointer; the message is a
        // static NUL-terminated string, released by a no-op cleanup.
        unsafe { *error = message.as_ptr().cast::<c_char>() };
    }
}

/// Advance `txn` to `next` when the current stage allows it.
fn advance(txn: &mut MockTxn, required: Stage, next: Stage) -> c_int {
    if txn.stage < required || txn.stage > next {
        return FAIL;
    }
    txn.stage = next;
    OK
}

pub unsafe fn msc_init() -> ModSecurityHandle {
    Box::into_raw(Box::new(MockEngine { _marker: 0 })).cast::<ModSecurity_t>()
}

pub unsafe fn msc_who_am_i(_msc: ModSecurityHandle) -> *const c_char {
    WHO_AM_I.as_ptr().cast::<c_char>()
}

pub unsafe fn msc_set_connector_info(_msc: ModSecurityHandle, _connector: *const c_char) {}

pub unsafe fn msc_set_log_cb(_msc: ModSecurityHandle, _cb: Option<ModSecLogCb>) {}

pub unsafe fn msc_cleanup(msc: ModSecurityHandle) {
    // SAFETY: `msc` came from `msc_init` (wrapper contract).
    drop(unsafe { Box::from_raw(msc.cast::<MockEngine>()) });
}

pub unsafe fn msc_create_rules_set() -> RulesSetHandle {
    Box::into_raw(Box::new(MockRules { block_status: None })).cast::<RulesSet_t>()
}

pub unsafe fn msc_rules_dump(_rules: *const RulesSet_t) {}

pub unsafe fn msc_rules_merge(
    rules_dst: RulesSetHandle,
    rules_from: RulesSetHandle,
    error: *mut *const c_char,
) -> c_int {
    if rules_dst.is_null() || rules_from.is_null() {
        set_error(error, ERR_NULL);
        return -1;
    }
    // SAFETY: both handles are live rules sets (wrapper contract).
    let from = unsafe { rules_state(rules_from) }.block_status;
    match from {
        Some(status) => {
            // SAFETY: as above.
            unsafe { rules_state(rules_dst) }.block_status = Some(status);
            1
        }
        None => 0,
    }
}

pub unsafe fn msc_rules_add_remote(
    _rules: RulesSetHandle,
    _key: *const c_char,
    _uri: *const c_char,
    error: *mut *const c_char,
) -> c_int {
    set_error(error, ERR_REMOTE);
    -1
}

pub unsafe fn msc_rules_add_file(
    rules: RulesSetHandle,
    file: *const c_char,
    error: *mut *const c_char,
) -> c_int {
    if rules.is_null() || file.is_null() {
        set_error(error, ERR_NULL);
        return -1;
    }
    // SAFETY: `file` is a NUL-terminated path (wrapper contract).
    let path = unsafe { CStr::from_ptr(file) }
        .to_string_lossy()
        .into_owned();
    match std::fs::read_to_string(&path) {
        // SAFETY: `rules` is a live rules set (wrapper contract).
        Ok(text) => unsafe { add_text(rules, &text, error) },
        // Missing, unreadable or non-UTF-8 rules file.
        Err(_) => {
            set_error(error, ERR_READ);
            -1
        }
    }
}

pub unsafe fn msc_rules_add(
    rules: RulesSetHandle,
    plain_rules: *const c_char,
    error: *mut *const c_char,
) -> c_int {
    if rules.is_null() || plain_rules.is_null() {
        set_error(error, ERR_NULL);
        return -1;
    }
    // SAFETY: `plain_rules` is NUL-terminated (wrapper contract).
    let text = unsafe { CStr::from_ptr(plain_rules) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: `rules` is a live rules set (wrapper contract).
    unsafe { add_text(rules, &text, error) }
}

/// Parse mock directives. Returns the number of `mock:block:` rules (other
/// lines are accepted as no-op directives) or `-1` for a malformed
/// `mock:block:` value.
///
/// # Safety
/// `rules` must be a live rules set.
unsafe fn add_text(rules: RulesSetHandle, text: &str, error: *mut *const c_char) -> c_int {
    let mut loaded = 0;
    for line in text.lines().map(str::trim) {
        let Some(value) = line.strip_prefix("mock:block:") else {
            continue;
        };
        let Ok(status) = value.parse::<i32>() else {
            set_error(error, ERR_SYNTAX);
            return -1;
        };
        // SAFETY: per the function contract.
        unsafe { rules_state(rules) }.block_status = Some(status);
        loaded += 1;
    }
    loaded
}

pub unsafe fn msc_rules_error_cleanup(_error: *const c_char) {
    // Mock error strings are static.
}

pub unsafe fn msc_rules_cleanup(rules: RulesSetHandle) -> c_int {
    // SAFETY: `rules` came from `msc_create_rules_set` (wrapper contract).
    drop(unsafe { Box::from_raw(rules.cast::<MockRules>()) });
    0
}

pub unsafe fn msc_new_transaction(
    _ms: ModSecurityHandle,
    rules: RulesSetHandle,
    _log_cb_data: *mut c_void,
) -> TransactionHandle {
    if rules.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: `rules` is a live rules set (wrapper contract).
    let block_status = unsafe { rules_state(rules) }.block_status;
    Box::into_raw(Box::new(MockTxn {
        stage: Stage::New,
        block_status,
        intervention_status: None,
        request_body_len: 0,
        response_body: Vec::new(),
    }))
    .cast::<Transaction_t>()
}

pub unsafe fn msc_new_transaction_with_id(
    ms: ModSecurityHandle,
    rules: RulesSetHandle,
    id: *const c_char,
    log_cb_data: *mut c_void,
) -> TransactionHandle {
    if id.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: forwarded under the same contract.
    unsafe { msc_new_transaction(ms, rules, log_cb_data) }
}

pub unsafe fn msc_process_connection(
    transaction: TransactionHandle,
    _client: *const c_char,
    _client_port: c_int,
    _server: *const c_char,
    _server_port: c_int,
) -> c_int {
    // SAFETY: live transaction (wrapper contract).
    advance(
        unsafe { txn_state(transaction) },
        Stage::New,
        Stage::Connected,
    )
}

pub unsafe fn msc_process_uri(
    transaction: TransactionHandle,
    uri: *const c_char,
    method: *const c_char,
    http_version: *const c_char,
) -> c_int {
    if uri.is_null() || method.is_null() || http_version.is_null() {
        return FAIL;
    }
    // SAFETY: live transaction (wrapper contract).
    advance(
        unsafe { txn_state(transaction) },
        Stage::Connected,
        Stage::Uri,
    )
}

pub unsafe fn msc_add_request_header(
    transaction: TransactionHandle,
    key: *const u8,
    value: *const u8,
) -> c_int {
    if key.is_null() || value.is_null() {
        return FAIL;
    }
    // SAFETY: live transaction (wrapper contract).
    let txn = unsafe { txn_state(transaction) };
    if txn.stage == Stage::Uri {
        OK
    } else {
        FAIL
    }
}

pub unsafe fn msc_add_n_request_header(
    transaction: TransactionHandle,
    key: *const u8,
    key_len: usize,
    value: *const u8,
    value_len: usize,
) -> c_int {
    // SAFETY: the wrapper passes slice pointers with their lengths.
    if unsafe { bytes(key, key_len) }.is_none() || unsafe { bytes(value, value_len) }.is_none() {
        return FAIL;
    }
    // SAFETY: live transaction (wrapper contract).
    let txn = unsafe { txn_state(transaction) };
    if txn.stage == Stage::Uri {
        OK
    } else {
        FAIL
    }
}

pub unsafe fn msc_process_request_headers(transaction: TransactionHandle) -> c_int {
    // SAFETY: live transaction (wrapper contract).
    let txn = unsafe { txn_state(transaction) };
    let rc = advance(txn, Stage::Uri, Stage::RequestHeaders);
    if rc == OK {
        if let Some(status) = txn.block_status {
            txn.intervention_status = Some(status);
        }
    }
    rc
}

pub unsafe fn msc_append_request_body(
    transaction: TransactionHandle,
    body: *const u8,
    size: usize,
) -> c_int {
    // SAFETY: the wrapper passes a slice pointer with its length.
    let Some(chunk) = (unsafe { bytes(body, size) }) else {
        return FAIL;
    };
    // SAFETY: live transaction (wrapper contract).
    let txn = unsafe { txn_state(transaction) };
    if txn.stage != Stage::RequestHeaders {
        return FAIL;
    }
    txn.request_body_len += chunk.len();
    OK
}

pub unsafe fn msc_process_request_body(transaction: TransactionHandle) -> c_int {
    // SAFETY: live transaction (wrapper contract).
    advance(
        unsafe { txn_state(transaction) },
        Stage::RequestHeaders,
        Stage::RequestBody,
    )
}

pub unsafe fn msc_request_body_from_file(
    _transaction: TransactionHandle,
    _path: *const c_char,
) -> c_int {
    // Documented mock limitation: file-backed bodies are not supported.
    FAIL
}

pub unsafe fn msc_process_response_headers(
    transaction: TransactionHandle,
    _code: c_int,
    protocol: *const c_char,
) -> c_int {
    if protocol.is_null() {
        return FAIL;
    }
    // SAFETY: live transaction (wrapper contract).
    advance(
        unsafe { txn_state(transaction) },
        Stage::RequestBody,
        Stage::ResponseHeaders,
    )
}

pub unsafe fn msc_add_response_header(
    transaction: TransactionHandle,
    key: *const u8,
    value: *const u8,
) -> c_int {
    if key.is_null() || value.is_null() {
        return FAIL;
    }
    // SAFETY: live transaction (wrapper contract).
    let txn = unsafe { txn_state(transaction) };
    if txn.stage == Stage::ResponseHeaders {
        OK
    } else {
        FAIL
    }
}

pub unsafe fn msc_add_n_response_header(
    transaction: TransactionHandle,
    key: *const u8,
    key_len: usize,
    value: *const u8,
    value_len: usize,
) -> c_int {
    // SAFETY: the wrapper passes slice pointers with their lengths.
    if unsafe { bytes(key, key_len) }.is_none() || unsafe { bytes(value, value_len) }.is_none() {
        return FAIL;
    }
    // SAFETY: live transaction (wrapper contract).
    let txn = unsafe { txn_state(transaction) };
    if txn.stage == Stage::ResponseHeaders {
        OK
    } else {
        FAIL
    }
}

pub unsafe fn msc_append_response_body(
    transaction: TransactionHandle,
    body: *const u8,
    size: usize,
) -> c_int {
    // SAFETY: the wrapper passes a slice pointer with its length.
    let Some(chunk) = (unsafe { bytes(body, size) }) else {
        return FAIL;
    };
    // SAFETY: live transaction (wrapper contract).
    let txn = unsafe { txn_state(transaction) };
    if txn.stage != Stage::ResponseHeaders {
        return FAIL;
    }
    txn.response_body.extend_from_slice(chunk);
    OK
}

pub unsafe fn msc_process_response_body(transaction: TransactionHandle) -> c_int {
    // SAFETY: live transaction (wrapper contract).
    advance(
        unsafe { txn_state(transaction) },
        Stage::ResponseHeaders,
        Stage::ResponseBody,
    )
}

pub unsafe fn msc_get_response_body(transaction: *const Transaction_t) -> *const c_char {
    // SAFETY: live transaction (wrapper contract); the wrapper copies the
    // bytes out before any further mutation.
    let txn = unsafe { &*transaction.cast::<MockTxn>() };
    txn.response_body.as_ptr().cast::<c_char>()
}

pub unsafe fn msc_get_response_body_length(transaction: TransactionHandle) -> usize {
    // SAFETY: live transaction (wrapper contract).
    unsafe { txn_state(transaction) }.response_body.len()
}

pub unsafe fn msc_get_request_body_length(transaction: TransactionHandle) -> usize {
    // SAFETY: live transaction (wrapper contract).
    unsafe { txn_state(transaction) }.request_body_len
}

pub unsafe fn msc_transaction_cleanup(transaction: TransactionHandle) {
    // SAFETY: `transaction` came from `msc_new_transaction*` (wrapper
    // contract).
    drop(unsafe { Box::from_raw(transaction.cast::<MockTxn>()) });
}

pub unsafe fn msc_intervention(
    transaction: TransactionHandle,
    intervention: *mut RawIntervention,
) -> c_int {
    if intervention.is_null() {
        return 0;
    }
    // SAFETY: live transaction (wrapper contract).
    let Some(status) = unsafe { txn_state(transaction) }.intervention_status else {
        return 0;
    };
    // SAFETY: `intervention` is a valid out-pointer (wrapper contract).
    let out = unsafe { &mut *intervention };
    out.status = status;
    out.disruptive = 1;
    1
}

pub unsafe fn msc_intervention_cleanup(_intervention: *mut RawIntervention) {
    // The mock never allocates url/log strings.
}

pub unsafe fn msc_process_logging(transaction: TransactionHandle) -> c_int {
    // SAFETY: live transaction (wrapper contract).
    advance(
        unsafe { txn_state(transaction) },
        Stage::RequestHeaders,
        Stage::Logging,
    )
}

pub unsafe fn msc_update_status_code(_transaction: TransactionHandle, _status: c_int) -> c_int {
    OK
}

pub unsafe fn msc_set_request_hostname(
    _transaction: TransactionHandle,
    hostname: *const u8,
) -> c_int {
    if hostname.is_null() {
        FAIL
    } else {
        OK
    }
}
