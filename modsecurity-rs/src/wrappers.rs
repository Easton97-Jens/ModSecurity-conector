//! Safe RAII wrappers around the libmodsecurity C API.
//!
//! Every `unsafe` call of the selected backend is owned by this module.
//! Handles are wrapped in types that are `!Send`/`!Sync` (the thread-safety
//! semantics of the C objects are not established here) and release their C
//! resources in `Drop`.
//!
//! ## Rule loading is process-global
//!
//! libmodsecurity's rule parser keeps process-global state. Loading rules
//! into two independent rule sets from two threads at the same time crashed
//! the test process (SIGSEGV) and produced cross-talk parse errors. Every
//! rules-set operation (create, load, merge, cleanup) therefore runs under
//! one process-wide lock, so independent rule sets on different threads are
//! sound. The lock covers only this crate's calls; another library in the
//! same process that drives the parser directly is outside its reach.

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::os::raw::{c_char, c_int};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::intervention::Intervention;
use crate::{ffi, Error};

/// Serializes every rules-set operation; see the module documentation.
static RULES_LOCK: Mutex<()> = Mutex::new(());

/// The lock guards no data (`()`), so a poisoned lock carries no broken
/// invariant: recover it instead of propagating the poison.
fn rules_lock() -> MutexGuard<'static, ()> {
    RULES_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Run one rules-loading call under [`RULES_LOCK`].
///
/// C convention (`rules_set.cc`): a negative return is an error and sets the
/// error string; zero or more is the number of rules loaded, so a
/// configuration with directives only (for example `SecRuleEngine On`)
/// returns `0` and is a success. The engine tests pin both cases.
fn load_rules(call: impl FnOnce(*mut *const c_char) -> c_int) -> Result<(), Error> {
    let mut error: *const c_char = std::ptr::null();
    let rc = {
        let _guard = rules_lock();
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
        let ptr = unsafe { ffi::msc_init() };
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
        unsafe { ffi::msc_set_connector_info(self.ptr, info.as_ptr()) };
        Ok(())
    }

    /// Engine identification string (`msc_who_am_i`).
    #[must_use]
    pub fn who_am_i(&self) -> Option<String> {
        unsafe { owned_string(ffi::msc_who_am_i(self.ptr)) }
    }

    /// Register the engine-wide server log callback (`msc_set_log_cb`).
    ///
    /// The callback receives libmodsecurity-owned data pointers; it must only
    /// be registered while the engine lives and must not unwind.
    pub fn set_log_callback(&self, callback: Option<ffi::ModSecLogCb>) {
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
            let _guard = rules_lock();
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
    /// [`Error::InvalidInput`] for a non-UTF-8-representable path.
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
    /// # Errors
    /// [`Error::RulesSet`] with the library error message on failure.
    pub fn add_remote(&self, key: Option<&str>, uri: &str) -> Result<(), Error> {
        let uri = cstring(uri)?;
        let key = match key {
            Some(key) => Some(cstring(key)?),
            None => None,
        };
        let key_ptr = key.as_ref().map_or(std::ptr::null(), |k| k.as_ptr());
        load_rules(|error| unsafe {
            ffi::msc_rules_add_remote(self.ptr, key_ptr, uri.as_ptr(), error)
        })
    }

    /// Merge `source` into this rules set (`msc_rules_merge`).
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
        let _guard = rules_lock();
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
        let ptr = unsafe {
            ffi::msc_new_transaction(engine.as_raw(), rules.as_raw(), std::ptr::null_mut())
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
        let ptr = unsafe {
            ffi::msc_new_transaction_with_id(
                engine.as_raw(),
                rules.as_raw(),
                id.as_ptr(),
                std::ptr::null_mut(),
            )
        };
        from_handle(ptr, "new_transaction_with_id")
    }

    /// `msc_process_connection`: connection metadata (client/server
    /// endpoints). A `None` endpoint is passed as a null string.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_connection(
        &mut self,
        client: Option<&str>,
        client_port: i32,
        server: Option<&str>,
        server_port: i32,
    ) -> Result<(), Error> {
        let client = optional_cstring(client)?;
        let server = optional_cstring(server)?;
        let rc = unsafe {
            ffi::msc_process_connection(
                self.ptr,
                client.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                client_port,
                server.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                server_port,
            )
        };
        check_transaction_rc(rc, "process_connection")
    }

    /// `msc_process_uri`: request target, HTTP method and version.
    ///
    /// The installed 3.0.14 header names the method parameter `protocol`;
    /// upstream libmodsecurity documents this position as the request method
    /// and the engine tests pin that semantics.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_uri(
        &mut self,
        uri: &str,
        method: &str,
        http_version: &str,
    ) -> Result<(), Error> {
        let uri = cstring(uri)?;
        let method = cstring(method)?;
        let http_version = cstring(http_version)?;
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
        check_transaction_rc(
            unsafe { ffi::msc_process_request_headers(self.ptr) },
            "process_request_headers",
        )
    }

    /// `msc_append_request_body`: append one body chunk.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn append_request_body(&mut self, body: &[u8]) -> Result<(), Error> {
        let rc = unsafe { ffi::msc_append_request_body(self.ptr, body.as_ptr(), body.len()) };
        check_transaction_rc(rc, "append_request_body")
    }

    /// `msc_process_request_body`.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_request_body(&mut self) -> Result<(), Error> {
        check_transaction_rc(
            unsafe { ffi::msc_process_request_body(self.ptr) },
            "process_request_body",
        )
    }

    /// `msc_request_body_from_file`: stream the request body from a file.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn request_body_from_file(&mut self, path: &str) -> Result<(), Error> {
        let path = cstring(path)?;
        let rc = unsafe { ffi::msc_request_body_from_file(self.ptr, path.as_ptr()) };
        check_transaction_rc(rc, "request_body_from_file")
    }

    /// `msc_process_response_headers`: response status and protocol.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_response_headers(&mut self, code: i32, protocol: &str) -> Result<(), Error> {
        let protocol = cstring(protocol)?;
        let rc = unsafe { ffi::msc_process_response_headers(self.ptr, code, protocol.as_ptr()) };
        check_transaction_rc(rc, "process_response_headers")
    }

    /// `msc_add_n_response_header`: add one response header by explicit
    /// lengths.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn add_response_header(&mut self, key: &[u8], value: &[u8]) -> Result<(), Error> {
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
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn append_response_body(&mut self, body: &[u8]) -> Result<(), Error> {
        let rc = unsafe { ffi::msc_append_response_body(self.ptr, body.as_ptr(), body.len()) };
        check_transaction_rc(rc, "append_response_body")
    }

    /// `msc_process_response_body`.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn process_response_body(&mut self) -> Result<(), Error> {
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
        let rc = unsafe { ffi::msc_update_status_code(self.ptr, status) };
        check_transaction_rc(rc, "update_status_code")
    }

    /// `msc_set_request_hostname`.
    ///
    /// # Errors
    /// [`Error::Transaction`] when the C API reports failure.
    pub fn set_request_hostname(&mut self, hostname: &[u8]) -> Result<(), Error> {
        let rc = unsafe { ffi::msc_set_request_hostname(self.ptr, hostname.as_ptr()) };
        check_transaction_rc(rc, "set_request_hostname")
    }

    /// The buffered response body, when any was captured.
    #[must_use]
    pub fn response_body(&self) -> Option<&[u8]> {
        unsafe {
            let len = ffi::msc_get_response_body_length(self.ptr);
            if len == 0 {
                return None;
            }
            let ptr = ffi::msc_get_response_body(self.ptr);
            if ptr.is_null() {
                return None;
            }
            Some(std::slice::from_raw_parts(ptr.cast::<u8>(), len))
        }
    }

    /// Fetch the current intervention (`msc_intervention`) as an owned
    /// [`Intervention`]. The C-owned strings are copied and released before
    /// this call returns.
    #[must_use]
    pub fn intervention(&mut self) -> Intervention {
        let mut raw = ffi::RawIntervention::cleaned();
        let reported = unsafe { ffi::msc_intervention(self.ptr, &mut raw) };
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
                intervention.url = Some(CStr::from_ptr(raw.url).to_string_lossy().into_owned());
            }
            if !raw.log.is_null() {
                intervention.log = Some(CStr::from_ptr(raw.log).to_string_lossy().into_owned());
            }
            ffi::msc_intervention_cleanup(&mut raw);
        }
        intervention
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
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

/// Transaction-call convention: a positive return is success. Rules calls
/// use the opposite convention and go through [`load_rules`] instead.
fn check_transaction_rc(rc: i32, phase: &'static str) -> Result<(), Error> {
    if rc > 0 {
        Ok(())
    } else {
        Err(Error::Transaction { phase, code: rc })
    }
}

fn rules_error(code: i32, error: *const c_char) -> Error {
    let message = unsafe { owned_string(error) }.unwrap_or_default();
    if !error.is_null() {
        unsafe { ffi::msc_rules_error_cleanup(error) };
    }
    Error::RulesSet { code, message }
}

fn cstring(value: &str) -> Result<CString, Error> {
    CString::new(value.as_bytes()).map_err(|_| Error::InvalidInput("interior NUL byte"))
}

fn optional_cstring(value: Option<&str>) -> Result<Option<CString>, Error> {
    value.map(cstring).transpose()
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
