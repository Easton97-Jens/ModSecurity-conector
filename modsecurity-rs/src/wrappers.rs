// SPDX-License-Identifier: Apache-2.0
//! Safe RAII wrappers around the libmodsecurity C API (v3.0.18).
//!
//! Every `unsafe` call of the selected backend is owned by this module.
//! Handles are wrapped in types that are `!Send`/`!Sync` and release their C
//! resources in `Drop`.
//!
//! ## Process-wide engine state and locking
//!
//! libModSecurity keeps process-wide state that is not tied to one object:
//! - the rule parser: loading rules into two independent rule sets from two
//!   threads at once crashed the test process (SIGSEGV);
//! - the shared-files map (`SecDebugLog`, `SecAuditLog`): rule loading and
//!   rule-set cleanup modify it while every transaction call reads it
//!   without a lock (review reproduction: SIGSEGV within about a second);
//! - `ModSecurity::~ModSecurity` (`msc_cleanup`) tears down the GeoIP
//!   database of the `GeoLookup` singleton, libxml2 and curl for the whole
//!   process.
//!
//! One process-wide reader-writer lock orders these calls. Engine creation
//! and teardown and every rule-set operation (create, load, merge, cleanup)
//! take the write side; every transaction call, including creation and
//! cleanup, takes the read side. Transactions on different threads still run
//! in parallel, but never while rules change or an engine is torn down. The
//! lock covers this crate's calls only.
//!
//! Dropping an [`Engine`] still tears down the process-wide state above for
//! every other engine: a rule set that uses `SecGeoLookupDb` stops matching
//! `@geoLookup` once any engine is dropped. Create one engine per process
//! and keep it for the lifetime of the process.

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::os::raw::{c_char, c_int};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use zeroize::Zeroizing;

use crate::intervention::Intervention;
use crate::{ffi, Error};

/// Orders process-wide libModSecurity state; see the module documentation.
static ENGINE_STATE: RwLock<()> = RwLock::new(());

/// Write side: engine lifecycle and every rule-set operation. The lock
/// guards no data (`()`), so a poisoned lock carries no broken invariant.
fn exclusive() -> RwLockWriteGuard<'static, ()> {
    ENGINE_STATE.write().unwrap_or_else(PoisonError::into_inner)
}

/// Read side: transaction calls and engine queries.
fn shared() -> RwLockReadGuard<'static, ()> {
    ENGINE_STATE.read().unwrap_or_else(PoisonError::into_inner)
}

/// Run one rules-loading call under the write lock.
///
/// C convention (`rules_set.cc`): a negative return is an error and sets the
/// error string; zero or more is the number of rules loaded, so a
/// configuration with directives only (for example `SecRuleEngine On`)
/// returns `0` and is a success. The engine tests pin both cases.
fn load_rules(call: impl FnOnce(*mut *const c_char) -> c_int) -> Result<(), Error> {
    let mut error: *const c_char = std::ptr::null();
    let rc = {
        let _guard = exclusive();
        call(&mut error)
    };
    if rc < 0 {
        return Err(rules_error(rc, error));
    }
    if !error.is_null() {
        // Defensive: release an error string the library set alongside a
        // success code.
        unsafe { ffi::msc_rules_error_cleanup(error) };
    }
    Ok(())
}

/// Owned libmodsecurity engine instance (`msc_init`/`msc_cleanup`).
///
/// Dropping it tears down process-wide libModSecurity state (see the module
/// documentation): keep one engine for the lifetime of the process.
pub struct Engine {
    ptr: ffi::ModSecurityHandle,
    _not_send: PhantomData<*mut ffi::ModSecurity_t>,
}

impl Engine {
    /// Create the engine (`msc_init`).
    ///
    /// # Errors
    /// [`Error::EngineInit`] when the C API returns a null handle.
    pub fn new() -> Result<Self, Error> {
        let ptr = {
            let _guard = exclusive();
            unsafe { ffi::msc_init() }
        };
        if ptr.is_null() {
            return Err(Error::EngineInit);
        }
        Ok(Self {
            ptr,
            _not_send: PhantomData,
        })
    }

    /// Identify the connector to the engine (`msc_set_connector_info`).
    ///
    /// # Errors
    /// [`Error::InvalidInput`] when `connector` contains an interior NUL.
    pub fn set_connector_info(&self, connector: &str) -> Result<(), Error> {
        let info = cstring(connector)?;
        let _guard = exclusive();
        unsafe { ffi::msc_set_connector_info(self.ptr, info.as_ptr()) };
        Ok(())
    }

    /// Engine identification string (`msc_who_am_i`), for example
    /// `ModSecurity v3.0.18 (Linux)`.
    #[must_use]
    pub fn who_am_i(&self) -> Option<String> {
        let _guard = shared();
        unsafe { owned_string(ffi::msc_who_am_i(self.ptr)) }
    }

    /// Register the engine-wide server log callback (`msc_set_log_cb`).
    ///
    /// The callback receives libmodsecurity-owned data pointers; it must only
    /// be registered while the engine lives and must not unwind.
    pub fn set_log_callback(&self, callback: Option<ffi::ModSecLogCb>) {
        let _guard = exclusive();
        unsafe { ffi::msc_set_log_cb(self.ptr, callback) };
    }

    /// The raw engine handle, for wrappers that embed this engine.
    #[must_use]
    pub fn as_raw(&self) -> ffi::ModSecurityHandle {
        self.ptr
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _guard = exclusive();
        unsafe { ffi::msc_cleanup(self.ptr) };
    }
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine").finish_non_exhaustive()
    }
}

/// Owned rules set (`msc_create_rules_set`/`msc_rules_cleanup`).
pub struct RuleSet {
    ptr: ffi::RulesSetHandle,
    _not_send: PhantomData<*mut ffi::RulesSet_t>,
}

impl RuleSet {
    /// Create an empty rules set (`msc_create_rules_set`).
    ///
    /// # Errors
    /// [`Error::RulesSet`] when the C API returns a null handle.
    pub fn new() -> Result<Self, Error> {
        let ptr = {
            let _guard = exclusive();
            unsafe { ffi::msc_create_rules_set() }
        };
        if ptr.is_null() {
            return Err(Error::RulesSet {
                code: 0,
                message: "rules set creation returned null".to_string(),
            });
        }
        Ok(Self {
            ptr,
            _not_send: PhantomData,
        })
    }

    /// Load rules from a file (`msc_rules_add_file`).
    ///
    /// # Errors
    /// [`Error::RulesSet`] with the library error message on failure,
    /// [`Error::InvalidInput`] for a path with an interior NUL.
    pub fn add_file(&self, path: &str) -> Result<(), Error> {
        let path = cstring(path)?;
        load_rules(|error| unsafe { ffi::msc_rules_add_file(self.ptr, path.as_ptr(), error) })
    }

    /// Load rules from a plain text blob (`msc_rules_add`).
    ///
    /// # Errors
    /// [`Error::RulesSet`] with the library error message on failure.
    pub fn add_plain(&self, rules: &str) -> Result<(), Error> {
        let plain = cstring(rules)?;
        load_rules(|error| unsafe { ffi::msc_rules_add(self.ptr, plain.as_ptr(), error) })
    }

    /// Load rules from a remote URL (`msc_rules_add_remote`).
    ///
    /// The key is required: the engine copies it into a `std::string`, so a
    /// NULL key throws a C++ exception that would abort the process. An empty
    /// key is passed through as an empty string. The connector's Common
    /// policy rejects remote rules; this call exists for completeness.
    ///
    /// # Errors
    /// [`Error::RulesSet`] with the library error message on failure.
    pub fn add_remote(&self, key: &str, uri: &str) -> Result<(), Error> {
        let key = cstring(key)?;
        let uri = cstring(uri)?;
        load_rules(|error| unsafe {
            ffi::msc_rules_add_remote(self.ptr, key.as_ptr(), uri.as_ptr(), error)
        })
    }

    /// Merge `source` into this rules set (`msc_rules_merge`). The rules are
    /// shared, the source keeps its own copy.
    ///
    /// # Errors
    /// [`Error::RulesSet`] with the library error message on failure.
    pub fn merge_from(&self, source: &mut RuleSet) -> Result<(), Error> {
        load_rules(|error| unsafe { ffi::msc_rules_merge(self.ptr, source.ptr, error) })
    }

    /// The raw rules-set handle, for wrappers that embed this set.
    #[must_use]
    pub fn as_raw(&self) -> ffi::RulesSetHandle {
        self.ptr
    }
}

impl Drop for RuleSet {
    fn drop(&mut self) {
        let _guard = exclusive();
        unsafe {
            ffi::msc_rules_cleanup(self.ptr);
        }
    }
}

impl std::fmt::Debug for RuleSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuleSet").finish_non_exhaustive()
    }
}

/// Result of appending one body chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyAppend {
    /// The chunk was accepted. With `SecRequestBodyLimitAction Reject` (or
    /// the response equivalent) an exceeded limit is also reported this way,
    /// together with a 403 intervention: check
    /// [`Transaction::intervention`] after every append.
    Accepted,
    /// The body limit was reached with `ProcessPartial`: the engine keeps the
    /// bytes up to the limit and drops the rest. Processing continues
    /// normally with the partial body. This is the only case in which the
    /// engine (v3.0.18) returns 0 from an append.
    LimitReachedProcessPartial,
}

/// Transaction bound to an engine and rules set.
///
/// The lifetime ties the transaction to the engine and rules-set borrows: the
/// C API requires both to outlive the transaction.
pub struct Transaction<'engine> {
    ptr: ffi::TransactionHandle,
    _engine: PhantomData<&'engine Engine>,
}

impl<'engine> Transaction<'engine> {
    /// Create a transaction (`msc_new_transaction`).
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API returns a null handle.
    pub fn new(engine: &'engine Engine, rules: &'engine RuleSet) -> Result<Self, Error> {
        let ptr = {
            let _guard = shared();
            unsafe {
                ffi::msc_new_transaction(engine.as_raw(), rules.as_raw(), std::ptr::null_mut())
            }
        };
        from_handle(ptr, "new_transaction")
    }

    /// Create a transaction with a fixed id (`msc_new_transaction_with_id`).
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API returns a null handle,
    /// [`Error::InvalidInput`] for an interior NUL in `id`.
    pub fn new_with_id(
        engine: &'engine Engine,
        rules: &'engine RuleSet,
        id: &str,
    ) -> Result<Self, Error> {
        let id = cstring(id)?;
        let ptr = {
            let _guard = shared();
            unsafe {
                ffi::msc_new_transaction_with_id(
                    engine.as_raw(),
                    rules.as_raw(),
                    id.as_ptr(),
                    std::ptr::null_mut(),
                )
            }
        };
        from_handle(ptr, "new_transaction_with_id")
    }

    /// `msc_process_connection`: client and server address and port.
    ///
    /// Both addresses are required: the engine copies them into
    /// `std::string`s, so a NULL address crashes the process.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure,
    /// [`Error::InvalidInput`] for an interior NUL.
    pub fn process_connection(
        &mut self,
        client: &str,
        client_port: i32,
        server: &str,
        server_port: i32,
    ) -> Result<(), Error> {
        let client = cstring(client)?;
        let server = cstring(server)?;
        let _guard = shared();
        let rc = unsafe {
            ffi::msc_process_connection(
                self.ptr,
                client.as_ptr(),
                client_port,
                server.as_ptr(),
                server_port,
            )
        };
        check_transaction_rc(rc, "process_connection")
    }

    /// `msc_process_uri`: request target, HTTP method and version.
    ///
    /// The header names the method parameter `protocol`; it carries the HTTP
    /// method (`REQUEST_METHOD`), which the engine tests pin.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_uri(
        &mut self,
        uri: &str,
        method: &str,
        http_version: &str,
    ) -> Result<(), Error> {
        self.process_uri_bytes(uri.as_bytes(), method.as_bytes(), http_version.as_bytes())
    }

    /// Byte-preserving `msc_process_uri`, including non-UTF-8 request targets.
    /// All temporary NUL-terminated copies are wiped after the synchronous call.
    ///
    /// # Errors
    /// Interior NUL or a native transaction failure.
    pub fn process_uri_bytes(
        &mut self,
        uri: &[u8],
        method: &[u8],
        http_version: &[u8],
    ) -> Result<(), Error> {
        let uri = cbytes(uri)?;
        let method = cbytes(method)?;
        let http_version = cbytes(http_version)?;
        let _guard = shared();
        // SAFETY: this exclusive transaction borrow owns a live native handle;
        // all pointers are owned NUL-terminated copies valid for this entire
        // synchronous API call. libModSecurity copies the metadata it retains.
        let rc = unsafe {
            ffi::msc_process_uri(
                self.ptr,
                uri.as_ptr(),
                method.as_ptr(),
                http_version.as_ptr(),
            )
        };
        check_transaction_rc(rc, "process_uri")
    }

    /// `msc_add_n_request_header`: add one request header by explicit lengths.
    /// Interior NUL bytes are preserved, matching the C API contract.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn add_request_header(&mut self, key: &[u8], value: &[u8]) -> Result<(), Error> {
        let _guard = shared();
        let rc = unsafe {
            ffi::msc_add_n_request_header(
                self.ptr,
                key.as_ptr(),
                key.len(),
                value.as_ptr(),
                value.len(),
            )
        };
        check_transaction_rc(rc, "add_request_header")
    }

    /// `msc_process_request_headers`.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_request_headers(&mut self) -> Result<(), Error> {
        let _guard = shared();
        check_transaction_rc(
            unsafe { ffi::msc_process_request_headers(self.ptr) },
            "process_request_headers",
        )
    }

    /// `msc_append_request_body`: append one body chunk.
    ///
    /// # Errors
    /// [`Error::Transaction`] for a return value the engine does not
    /// document (anything other than 0 or 1).
    pub fn append_request_body(&mut self, body: &[u8]) -> Result<BodyAppend, Error> {
        let _guard = shared();
        let rc = unsafe { ffi::msc_append_request_body(self.ptr, body.as_ptr(), body.len()) };
        body_append(rc, "append_request_body")
    }

    /// `msc_process_request_body`.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_request_body(&mut self) -> Result<(), Error> {
        let _guard = shared();
        check_transaction_rc(
            unsafe { ffi::msc_process_request_body(self.ptr) },
            "process_request_body",
        )
    }

    /// `msc_get_request_body_length`: the number of request-body bytes the
    /// engine holds. With `SecRequestBodyLimitAction ProcessPartial` it
    /// stops at the limit, so it can be smaller than the bytes offered; the
    /// connector runtime compares the two to report truncation and to fail
    /// closed when the engine claims more than it was given.
    #[must_use]
    pub fn request_body_length(&self) -> usize {
        let _guard = shared();
        // SAFETY: `self.ptr` is a live transaction owned by `self`; the call
        // only reads the engine's request-body buffer.
        unsafe { ffi::msc_get_request_body_length(self.ptr) }
    }

    /// `msc_request_body_from_file`: stream the request body from a file.
    ///
    /// The engine returns the same value for "file cannot be read" and for
    /// "body limit reached with ProcessPartial". This wrapper opens the file
    /// first, so an unreadable file is reported as
    /// [`Error::InvalidInput`]; a 0 from the engine after that is reported as
    /// [`BodyAppend::LimitReachedProcessPartial`].
    ///
    /// # Errors
    /// [`Error::InvalidInput`] when the file cannot be opened for reading.
    pub fn request_body_from_file(&mut self, path: &str) -> Result<BodyAppend, Error> {
        if std::fs::File::open(path).is_err() {
            return Err(Error::InvalidInput("request body file cannot be opened"));
        }
        let path = cstring(path)?;
        let _guard = shared();
        let rc = unsafe { ffi::msc_request_body_from_file(self.ptr, path.as_ptr()) };
        body_append(rc, "request_body_from_file")
    }

    /// `msc_process_response_headers`: response status and protocol.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_response_headers(&mut self, code: i32, protocol: &str) -> Result<(), Error> {
        self.process_response_headers_bytes(code, protocol.as_bytes())
    }

    /// Byte-valued equivalent of [`Self::process_response_headers`].
    ///
    /// # Errors
    /// Interior NUL or a native transaction failure.
    pub fn process_response_headers_bytes(
        &mut self,
        code: i32,
        protocol: &[u8],
    ) -> Result<(), Error> {
        let protocol = cbytes(protocol)?;
        let _guard = shared();
        // SAFETY: live exclusively borrowed transaction and owned terminated
        // protocol copy remain valid until this synchronous call returns.
        let rc = unsafe { ffi::msc_process_response_headers(self.ptr, code, protocol.as_ptr()) };
        check_transaction_rc(rc, "process_response_headers")
    }

    /// `msc_add_n_response_header`: add one response header by explicit
    /// lengths.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn add_response_header(&mut self, key: &[u8], value: &[u8]) -> Result<(), Error> {
        let _guard = shared();
        let rc = unsafe {
            ffi::msc_add_n_response_header(
                self.ptr,
                key.as_ptr(),
                key.len(),
                value.as_ptr(),
                value.len(),
            )
        };
        check_transaction_rc(rc, "add_response_header")
    }

    /// `msc_append_response_body`: append one response-body chunk.
    ///
    /// # Errors
    /// [`Error::Transaction`] for a return value the engine does not
    /// document (anything other than 0 or 1).
    pub fn append_response_body(&mut self, body: &[u8]) -> Result<BodyAppend, Error> {
        let _guard = shared();
        let rc = unsafe { ffi::msc_append_response_body(self.ptr, body.as_ptr(), body.len()) };
        body_append(rc, "append_response_body")
    }

    /// `msc_process_response_body`.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_response_body(&mut self) -> Result<(), Error> {
        let _guard = shared();
        check_transaction_rc(
            unsafe { ffi::msc_process_response_body(self.ptr) },
            "process_response_body",
        )
    }

    /// `msc_process_logging`: run the logging phase.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_logging(&mut self) -> Result<(), Error> {
        let _guard = shared();
        check_transaction_rc(
            unsafe { ffi::msc_process_logging(self.ptr) },
            "process_logging",
        )
    }

    /// `msc_update_status_code`.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn update_status_code(&mut self, status: i32) -> Result<(), Error> {
        let _guard = shared();
        let rc = unsafe { ffi::msc_update_status_code(self.ptr, status) };
        check_transaction_rc(rc, "update_status_code")
    }

    /// `msc_set_request_hostname`.
    ///
    /// The engine reads the hostname with `strlen`, so it is passed as a
    /// NUL-terminated copy.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure,
    /// [`Error::InvalidInput`] for an interior NUL.
    pub fn set_request_hostname(&mut self, hostname: &str) -> Result<(), Error> {
        self.set_request_hostname_bytes(hostname.as_bytes())
    }

    /// Byte-valued equivalent of [`Self::set_request_hostname`], without
    /// converting or replacing obs-text bytes.
    ///
    /// # Errors
    /// Interior NUL or a native transaction failure.
    pub fn set_request_hostname_bytes(&mut self, hostname: &[u8]) -> Result<(), Error> {
        let hostname = cbytes(hostname)?;
        let _guard = shared();
        // SAFETY: live exclusively borrowed transaction and owned terminated
        // hostname copy; the native API copies it before returning.
        let rc = unsafe { ffi::msc_set_request_hostname(self.ptr, hostname.as_ptr().cast::<u8>()) };
        check_transaction_rc(rc, "set_request_hostname")
    }

    /// Rule ids of the rule messages selected for logging
    /// (`msc_get_rules_messages_size` + `msc_get_rules_messages_rule_ids`,
    /// new in libModSecurity v3.0.18).
    ///
    /// Only rules whose message is logged appear here: a matching rule with
    /// `nolog` does not.
    #[must_use]
    pub fn logged_rule_ids(&self) -> Vec<i64> {
        let _guard = shared();
        let size = unsafe { ffi::msc_get_rules_messages_size(self.ptr) };
        if size == 0 {
            return Vec::new();
        }
        let mut ids = vec![0_i64; size];
        let written =
            unsafe { ffi::msc_get_rules_messages_rule_ids(self.ptr, ids.as_mut_ptr(), ids.len()) };
        ids.truncate(written.min(size));
        ids
    }

    /// Fetch the pending intervention (`msc_intervention`) as an owned
    /// [`Intervention`]. The C-owned strings are copied and released before
    /// this call returns.
    ///
    /// The engine reports a disruptive intervention once: after it was
    /// fetched, the next call reports none.
    #[must_use]
    pub fn intervention(&mut self) -> Intervention {
        let mut raw = ffi::RawIntervention::cleaned();
        let reported = {
            let _guard = shared();
            unsafe { ffi::msc_intervention(self.ptr, &mut raw) }
        };
        let mut intervention = Intervention {
            reported: reported != 0,
            status: raw.status,
            pause: raw.pause != 0,
            disruptive: raw.disruptive != 0,
            url: None,
            log: None,
        };
        unsafe {
            if !raw.url.is_null() {
                intervention.url = Some(CStr::from_ptr(raw.url).to_bytes().to_vec());
            }
            if !raw.log.is_null() {
                intervention.log = Some(CStr::from_ptr(raw.log).to_bytes().to_vec());
            }
            ffi::msc_intervention_cleanup(&mut raw);
        }
        intervention
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        let _guard = shared();
        unsafe { ffi::msc_transaction_cleanup(self.ptr) };
    }
}

impl std::fmt::Debug for Transaction<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transaction").finish_non_exhaustive()
    }
}

fn from_handle<'engine>(
    ptr: ffi::TransactionHandle,
    phase: &'static str,
) -> Result<Transaction<'engine>, Error> {
    if ptr.is_null() {
        return Err(Error::Transaction { phase, code: 0 });
    }
    Ok(Transaction {
        ptr,
        _engine: PhantomData,
    })
}

/// Transaction-call convention: only `1` is success, as in the Common
/// contract `msconnector_native_phase_succeeded` (`native_result.h`). Every
/// v3.0.18 transaction call returns `true`/`1` on success, so an unexpected
/// positive value is refused instead of accepted. Body appends use
/// [`body_append`], rules calls use [`load_rules`].
fn check_transaction_rc(rc: i32, phase: &'static str) -> Result<(), Error> {
    if rc == 1 {
        Ok(())
    } else {
        Err(Error::Transaction { phase, code: rc })
    }
}

/// Body-append convention (v3.0.18 `transaction.cc`): 1 accepted, 0 limit
/// reached with ProcessPartial; nothing else is documented.
fn body_append(rc: i32, phase: &'static str) -> Result<BodyAppend, Error> {
    match rc {
        1 => Ok(BodyAppend::Accepted),
        0 => Ok(BodyAppend::LimitReachedProcessPartial),
        code => Err(Error::Transaction { phase, code }),
    }
}

fn rules_error(code: i32, error: *const c_char) -> Error {
    let message = unsafe { owned_string(error) }.unwrap_or_default();
    if !error.is_null() {
        unsafe { ffi::msc_rules_error_cleanup(error) };
    }
    Error::RulesSet { code, message }
}

fn cstring(value: &str) -> Result<Zeroizing<CString>, Error> {
    cbytes(value.as_bytes())
}

fn cbytes(value: &[u8]) -> Result<Zeroizing<CString>, Error> {
    // Validate before allocating: NulError would otherwise own an unwiped copy
    // of rejected private metadata.
    if value.contains(&0) {
        return Err(Error::InvalidInput("interior NUL byte"));
    }
    CString::new(value)
        .map(Zeroizing::new)
        .map_err(|_| Error::InvalidInput("interior NUL byte"))
}

/// # Safety
/// `ptr` must be a valid NUL-terminated C string or null.
unsafe fn owned_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // Safety per contract: `ptr` is NUL-terminated.
    Some(
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_metadata_copy_preserves_bytes_and_rejects_nul_before_allocating() {
        assert_eq!(cbytes(b"/raw-\xff").unwrap().as_bytes(), b"/raw-\xff");
        assert_eq!(cbytes(b"").unwrap().as_bytes_with_nul(), b"\0");
        assert!(matches!(cbytes(b"/bad\0tail"), Err(Error::InvalidInput(_))));
    }

    #[test]
    fn only_one_is_a_successful_transaction_call() {
        assert!(check_transaction_rc(1, "process_uri").is_ok());
        for rc in [0, -1, 2, i32::MAX, i32::MIN] {
            match check_transaction_rc(rc, "process_uri") {
                Err(Error::Transaction { phase, code }) => {
                    assert_eq!((phase, code), ("process_uri", rc));
                }
                other => panic!("rc {rc} must be refused, got {other:?}"),
            }
        }
    }

    #[test]
    fn body_append_accepts_only_one_and_zero() {
        assert!(matches!(body_append(1, "a"), Ok(BodyAppend::Accepted)));
        assert!(matches!(
            body_append(0, "a"),
            Ok(BodyAppend::LimitReachedProcessPartial)
        ));
        for rc in [-1, 2, i32::MAX] {
            assert!(matches!(
                body_append(rc, "a"),
                Err(Error::Transaction { code, .. }) if code == rc
            ));
        }
    }
}
