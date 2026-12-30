// SPDX-License-Identifier: Apache-2.0
//! Raw libmodsecurity v3 C API declarations (`engine` backend).
//!
//! Signatures are transcribed from the libModSecurity v3.0.18 headers. The
//! declarations of v3.0.14 are a subset (verified by diffing both header
//! sets); v3.0.18 adds `msc_get_rules_messages_size` and
//! `msc_get_rules_messages_rule_ids`, so the build adapter requires v3.0.18.
//! All C types stay opaque; the safe wrappers in this crate own every call
//! into this module.
//!
//! `transaction.h` names the third `msc_process_uri` parameter `protocol`;
//! it carries the HTTP method (`REQUEST_METHOD`). The declaration keeps the
//! header's name; the safe wrapper exposes it as the request method and the
//! engine tests pin that semantics.

use std::os::raw::{c_char, c_int, c_void};

/// Opaque C type behind `ModSecurity *`.
#[allow(non_camel_case_types)]
pub enum ModSecurity_t {}
/// Opaque C type behind `RulesSet *`.
#[allow(non_camel_case_types)]
pub enum RulesSet_t {}
/// Opaque C type behind `Transaction *`.
#[allow(non_camel_case_types)]
pub enum Transaction_t {}

/// Owned engine handle (`ModSecurity *`).
pub type ModSecurityHandle = *mut ModSecurity_t;
/// Owned rules-set handle (`RulesSet *`).
pub type RulesSetHandle = *mut RulesSet_t;
/// Owned transaction handle (`Transaction *`).
pub type TransactionHandle = *mut Transaction_t;

/// `typedef void (*ModSecLogCb)(void *, const void *);`
pub type ModSecLogCb = unsafe extern "C" fn(*mut c_void, *const c_void);

/// `ModSecurityIntervention_t` (modsecurity/intervention.h). `url` and `log`
/// are owned by the caller until [`msc_intervention_cleanup`] releases them.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RawIntervention {
    /// Disposition status; the engine default is `200`.
    pub status: c_int,
    /// Pause request; the engine default is `0`.
    pub pause: c_int,
    /// Redirect target, owned by the caller until `msc_intervention_cleanup`.
    pub url: *mut c_char,
    /// Log data, owned by the caller until `msc_intervention_cleanup`.
    pub log: *mut c_char,
    /// Disruptive flag; the engine default is `0`.
    pub disruptive: c_int,
}

impl RawIntervention {
    /// Mirrors `intervention::clean` from the C header: neutral defaults with
    /// no owned strings.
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

// Per-function documentation is intentionally not duplicated here: the
// signatures mirror the installed libmodsecurity headers verbatim and the
// safe wrappers in `wrappers.rs` carry the semantic documentation.
#[allow(missing_docs)]
extern "C" {
    // modsecurity.h
    pub fn msc_init() -> ModSecurityHandle;
    pub fn msc_who_am_i(msc: ModSecurityHandle) -> *const c_char;
    pub fn msc_set_connector_info(msc: ModSecurityHandle, connector: *const c_char);
    pub fn msc_set_log_cb(msc: ModSecurityHandle, cb: Option<ModSecLogCb>);
    pub fn msc_cleanup(msc: ModSecurityHandle);

    // rules_set.h
    pub fn msc_create_rules_set() -> RulesSetHandle;
    pub fn msc_rules_dump(rules: *const RulesSet_t);
    pub fn msc_rules_merge(
        rules_dst: RulesSetHandle,
        rules_from: RulesSetHandle,
        error: *mut *const c_char,
    ) -> c_int;
    pub fn msc_rules_add_remote(
        rules: RulesSetHandle,
        key: *const c_char,
        uri: *const c_char,
        error: *mut *const c_char,
    ) -> c_int;
    pub fn msc_rules_add_file(
        rules: RulesSetHandle,
        file: *const c_char,
        error: *mut *const c_char,
    ) -> c_int;
    pub fn msc_rules_add(
        rules: RulesSetHandle,
        plain_rules: *const c_char,
        error: *mut *const c_char,
    ) -> c_int;
    pub fn msc_rules_error_cleanup(error: *const c_char);
    pub fn msc_rules_cleanup(rules: RulesSetHandle) -> c_int;

    // transaction.h
    pub fn msc_new_transaction(
        ms: ModSecurityHandle,
        rules: RulesSetHandle,
        log_cb_data: *mut c_void,
    ) -> TransactionHandle;
    pub fn msc_new_transaction_with_id(
        ms: ModSecurityHandle,
        rules: RulesSetHandle,
        id: *const c_char,
        log_cb_data: *mut c_void,
    ) -> TransactionHandle;
    pub fn msc_process_connection(
        transaction: TransactionHandle,
        client: *const c_char,
        client_port: c_int,
        server: *const c_char,
        server_port: c_int,
    ) -> c_int;
    pub fn msc_process_request_headers(transaction: TransactionHandle) -> c_int;
    pub fn msc_add_request_header(
        transaction: TransactionHandle,
        key: *const u8,
        value: *const u8,
    ) -> c_int;
    pub fn msc_add_n_request_header(
        transaction: TransactionHandle,
        key: *const u8,
        key_len: usize,
        value: *const u8,
        value_len: usize,
    ) -> c_int;
    pub fn msc_process_request_body(transaction: TransactionHandle) -> c_int;
    pub fn msc_append_request_body(
        transaction: TransactionHandle,
        body: *const u8,
        size: usize,
    ) -> c_int;
    pub fn msc_request_body_from_file(transaction: TransactionHandle, path: *const c_char)
        -> c_int;
    pub fn msc_process_response_headers(
        transaction: TransactionHandle,
        code: c_int,
        protocol: *const c_char,
    ) -> c_int;
    pub fn msc_add_response_header(
        transaction: TransactionHandle,
        key: *const u8,
        value: *const u8,
    ) -> c_int;
    pub fn msc_add_n_response_header(
        transaction: TransactionHandle,
        key: *const u8,
        key_len: usize,
        value: *const u8,
        value_len: usize,
    ) -> c_int;
    pub fn msc_process_response_body(transaction: TransactionHandle) -> c_int;
    pub fn msc_append_response_body(
        transaction: TransactionHandle,
        body: *const u8,
        size: usize,
    ) -> c_int;
    pub fn msc_process_uri(
        transaction: TransactionHandle,
        uri: *const c_char,
        protocol: *const c_char,
        http_version: *const c_char,
    ) -> c_int;
    pub fn msc_get_response_body(transaction: *const Transaction_t) -> *const c_char;
    pub fn msc_get_response_body_length(transaction: TransactionHandle) -> usize;
    pub fn msc_get_request_body_length(transaction: TransactionHandle) -> usize;
    pub fn msc_transaction_cleanup(transaction: TransactionHandle);
    pub fn msc_intervention(
        transaction: TransactionHandle,
        intervention: *mut RawIntervention,
    ) -> c_int;
    pub fn msc_intervention_cleanup(intervention: *mut RawIntervention);
    pub fn msc_process_logging(transaction: TransactionHandle) -> c_int;
    pub fn msc_update_status_code(transaction: TransactionHandle, status: c_int) -> c_int;
    pub fn msc_set_request_hostname(transaction: TransactionHandle, hostname: *const u8) -> c_int;

    // transaction.h, new in v3.0.18
    pub fn msc_get_rules_messages_size(transaction: *const Transaction_t) -> usize;
    pub fn msc_get_rules_messages_rule_ids(
        transaction: *const Transaction_t,
        ids: *mut i64,
        ids_len: usize,
    ) -> usize;
}
