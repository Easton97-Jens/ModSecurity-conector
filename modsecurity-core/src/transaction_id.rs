// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/transaction_id.c` and its header.
//!
//! Transaction-id resolution chain with C-preserved semantics: fixed
//! 128-byte result buffer, validation rules (no control characters, no
//! leading/trailing whitespace, bounded length) and the precedence order
//! `static config value` → `config expression` → `host request id` →
//! `request header` → `fallback id`.
//!
//! Mapping decision: the C context reads `config->transaction_id`,
//! `config->transaction_id_expr`, `request->headers` and callback pointers.
//! The Rust context carries those inputs as explicit `Option` fields so the
//! resolver stays testable without the full config port.
//!
//! Intended deviation from C: a NUL byte inside an id string is rejected.
//! C measures ids with `strlen` and would accept the part before the NUL
//! (`"req-1\0evil"` becomes `"req-1"`); silently shortening an id is not
//! wanted, so the Rust port treats the NUL as an invalid control byte.
//!
//! Caller contract (from `common/runtime/msconnector_runtime.c`): an empty
//! host request id is passed as `None`, not `Some("")`. `Some("")` is an
//! invalid id in both C and Rust.

use crate::error::{Error, ErrorCode};
use crate::headers;

/// `char value[128]` from `msconnector_transaction_id_result`.
pub const VALUE_LEN: usize = 128;

/// `msconnector_transaction_id_source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionIdSource {
    /// `MSCONNECTOR_TRANSACTION_ID_SOURCE_NONE`
    None,
    /// `MSCONNECTOR_TRANSACTION_ID_SOURCE_STATIC`
    Static,
    /// `MSCONNECTOR_TRANSACTION_ID_SOURCE_EXPR`
    Expr,
    /// `MSCONNECTOR_TRANSACTION_ID_SOURCE_HOST`
    Host,
    /// `MSCONNECTOR_TRANSACTION_ID_SOURCE_HEADER`
    Header,
    /// `MSCONNECTOR_TRANSACTION_ID_SOURCE_FALLBACK`
    Fallback,
}

/// `msconnector_transaction_id_source_name`.
#[must_use]
pub fn source_name(source: TransactionIdSource) -> &'static str {
    match source {
        TransactionIdSource::None => "none",
        TransactionIdSource::Static => "static",
        TransactionIdSource::Expr => "expr",
        TransactionIdSource::Host => "host",
        TransactionIdSource::Header => "header",
        TransactionIdSource::Fallback => "fallback",
    }
}

/// `msconnector_transaction_id_result`: fixed buffer plus source tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionIdResult {
    /// Which resolution path produced the value.
    pub source: TransactionIdSource,
    value: [u8; VALUE_LEN],
    value_len: usize,
}

impl Default for TransactionIdResult {
    fn default() -> Self {
        Self {
            source: TransactionIdSource::None,
            value: [0; VALUE_LEN],
            value_len: 0,
        }
    }
}

impl TransactionIdResult {
    /// The resolved id bytes (never contains the C NUL terminator).
    #[must_use]
    pub fn value(&self) -> &[u8] {
        &self.value[..self.value_len]
    }

    /// The resolved id as UTF-8, when it is valid UTF-8.
    #[must_use]
    pub fn value_str(&self) -> Option<&str> {
        std::str::from_utf8(self.value()).ok()
    }

    /// `copy_n` into the fixed result buffer, C semantics: validate first,
    /// reject values that would not fit (`size >= VALUE_LEN`).
    fn set_from(&mut self, source: TransactionIdSource, value: &[u8]) -> Result<(), Error> {
        if !validate_slice(value) || value.len() >= VALUE_LEN {
            return Err(fail_invalid_config("invalid transaction id"));
        }
        self.value = [0; VALUE_LEN];
        self.value[..value.len()].copy_from_slice(value);
        self.value_len = value.len();
        self.source = source;
        Ok(())
    }
}

/// C `isspace` over the C locale set.
fn c_isspace(value: u8) -> bool {
    matches!(value, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// C `validate_n` for a byte slice (the `value == 0` case is carried by the
/// `Option`/type system).
fn validate_slice(value: &[u8]) -> bool {
    if value.is_empty() || value.len() >= VALUE_LEN {
        return false;
    }
    if c_isspace(value[0]) || c_isspace(value[value.len() - 1]) {
        return false;
    }
    for &ch in value {
        // C checks `ch < 32 || ch == 127 || ch > 126` over `unsigned char`:
        // every byte at or above 127 is rejected, which also keeps multi-byte
        // UTF-8 sequences out of transaction ids.
        if !(32..127).contains(&ch) {
            return false;
        }
    }
    true
}

/// `msconnector_transaction_id_validate`.
#[must_use]
pub fn validate(value: &str) -> bool {
    validate_slice(value.as_bytes())
}

/// `msconnector_transaction_id_copy`: validate and copy `value` into `out`
/// including the C NUL terminator. Returns the C success flag.
///
/// C semantics: an empty or undersized `out` fails; a value at least as long
/// as `out` fails; otherwise the value plus a NUL terminator is written.
#[must_use]
pub fn copy(value: &str, out: &mut [u8]) -> bool {
    let bytes = value.as_bytes();
    if !out.is_empty() {
        out[0] = 0;
    }
    if !validate_slice(bytes) || out.is_empty() || bytes.len() >= out.len() {
        return false;
    }
    out[..bytes.len()].copy_from_slice(bytes);
    out[bytes.len()] = 0;
    true
}

/// `msconnector_transaction_id_expr_eval`: writes into the fixed result
/// buffer (NUL-terminated like the C callback contract) and reports success.
pub type ExprEval<'a> = dyn Fn(&mut [u8; VALUE_LEN]) -> bool + 'a;

/// `msconnector_transaction_id_context` with the inputs the resolver reads.
#[derive(Default)]
pub struct TransactionIdContext<'a> {
    /// `config->transaction_id`
    pub config_transaction_id: Option<&'a str>,
    /// `config->transaction_id_expr`; presence enables the expression path.
    pub config_transaction_id_expr: Option<&'a str>,
    /// `ctx->host_request_id`
    pub host_request_id: Option<&'a str>,
    /// `ctx->fallback_id`
    pub fallback_id: Option<&'a str>,
    /// `ctx->header_name`
    pub header_name: Option<&'a str>,
    /// `ctx->request->headers`
    pub request_headers: Option<&'a [headers::Header<'a>]>,
    /// `ctx->expr_eval`
    pub expr_eval: Option<&'a ExprEval<'a>>,
}

fn fail_invalid_config(message: &'static str) -> Error {
    Error::with(ErrorCode::InvalidConfig, message, "transaction_id")
}

fn fail_internal(message: &'static str) -> Error {
    Error::with(ErrorCode::Internal, message, "transaction_id")
}

/// `msconnector_transaction_id_resolve`.
///
/// # Errors
/// The C error table: `invalid transaction id`, `transaction id expression
/// callback is required`, `transaction id expression failed`, `invalid
/// transaction id expression result`, `no transaction id source available`.
pub fn resolve(ctx: &TransactionIdContext) -> Result<TransactionIdResult, Error> {
    let mut result = TransactionIdResult::default();

    if let Some(value) = ctx.config_transaction_id {
        result.set_from(TransactionIdSource::Static, value.as_bytes())?;
        return Ok(result);
    }

    if ctx.config_transaction_id_expr.is_some() {
        let Some(expr_eval) = ctx.expr_eval else {
            return Err(fail_invalid_config(
                "transaction id expression callback is required",
            ));
        };
        let mut buffer = [0u8; VALUE_LEN];
        if !expr_eval(&mut buffer) {
            return Err(fail_invalid_config("transaction id expression failed"));
        }
        // C `bounded_cstr_len`: scan for the NUL terminator within the buffer.
        let Some(nul_index) = buffer.iter().position(|&b| b == 0) else {
            return Err(fail_invalid_config(
                "invalid transaction id expression result",
            ));
        };
        if !validate_slice(&buffer[..nul_index]) {
            return Err(fail_invalid_config(
                "invalid transaction id expression result",
            ));
        }
        result.value = buffer;
        result.value_len = nul_index;
        result.source = TransactionIdSource::Expr;
        return Ok(result);
    }

    if let Some(value) = ctx.host_request_id {
        result.set_from(TransactionIdSource::Host, value.as_bytes())?;
        return Ok(result);
    }

    if let (Some(header_name), Some(request_headers)) = (ctx.header_name, ctx.request_headers) {
        if let Some(header) = headers::find_first(request_headers, header_name) {
            match header.value {
                Some(value) => {
                    result.set_from(TransactionIdSource::Header, value)?;
                    return Ok(result);
                }
                // C: `copy_n(0, ...)` fails validation and reports the
                // invalid-transaction-id error.
                None => return Err(fail_invalid_config("invalid transaction id")),
            }
        }
    }

    if let Some(value) = ctx.fallback_id {
        result.set_from(TransactionIdSource::Fallback, value.as_bytes())?;
        return Ok(result);
    }

    Err(fail_internal("no transaction id source available"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::Header;

    fn header(name: &'static str, value: Option<&'static str>) -> Header<'static> {
        Header {
            name: name.as_bytes(),
            value: value.map(str::as_bytes),
        }
    }

    #[test]
    fn validate_matches_c_rules() {
        assert!(validate("txn-12345"));
        assert!(validate("abcde-123456"));
        assert!(validate("custom-id"));
        assert!(validate(&"x".repeat(127)));
        assert!(!validate(&"x".repeat(128)));
        assert!(!validate(""));
        assert!(!validate(" lead"));
        assert!(!validate("trail "));
        assert!(!validate("tab\t"));
        assert!(!validate("a\u{1}b"));
        assert!(!validate("del\u{7f}"));
        assert!(!validate("über"));
    }

    #[test]
    fn copy_matches_c_semantics() {
        let mut out = [0u8; 16];
        assert!(copy("txn-12345", &mut out));
        assert_eq!(&out[..10], b"txn-12345\x00");

        let mut small = [0u8; 4];
        assert!(!copy("txn-12345", &mut small));
        assert_eq!(small, [0, 0, 0, 0]);

        let mut empty: [u8; 0] = [];
        assert!(!copy("txn", &mut empty));

        assert!(!copy(" lead", &mut out));
    }

    #[test]
    fn precedence_chain_matches_c() {
        // static wins over everything
        let ctx = TransactionIdContext {
            config_transaction_id: Some("static-id"),
            host_request_id: Some("host-id"),
            fallback_id: Some("fallback-id"),
            ..TransactionIdContext::default()
        };
        let result = resolve(&ctx).expect("static resolves");
        assert_eq!(result.source, TransactionIdSource::Static);
        assert_eq!(result.value_str(), Some("static-id"));

        // host before header/fallback
        let ctx = TransactionIdContext {
            host_request_id: Some("host-id"),
            fallback_id: Some("fallback-id"),
            ..TransactionIdContext::default()
        };
        let result = resolve(&ctx).expect("host resolves");
        assert_eq!(result.source, TransactionIdSource::Host);

        // fallback last
        let ctx = TransactionIdContext {
            fallback_id: Some("fallback-id"),
            ..TransactionIdContext::default()
        };
        let result = resolve(&ctx).expect("fallback resolves");
        assert_eq!(result.source, TransactionIdSource::Fallback);

        // nothing available
        let ctx = TransactionIdContext::default();
        let error = resolve(&ctx).unwrap_err();
        assert_eq!(error.code, ErrorCode::Internal);
        assert_eq!(
            error.message.as_deref(),
            Some("no transaction id source available")
        );
    }

    #[test]
    fn expression_path_matches_c() {
        let eval = |buffer: &mut [u8; VALUE_LEN]| -> bool {
            let id = b"expr-id-42\0";
            buffer[..id.len()].copy_from_slice(id);
            true
        };
        let ctx = TransactionIdContext {
            config_transaction_id_expr: Some("${request.uuid}"),
            expr_eval: Some(&eval),
            ..TransactionIdContext::default()
        };
        let result = resolve(&ctx).expect("expr resolves");
        assert_eq!(result.source, TransactionIdSource::Expr);
        assert_eq!(result.value_str(), Some("expr-id-42"));

        // callback refused
        let failing = |_buffer: &mut [u8; VALUE_LEN]| -> bool { false };
        let ctx = TransactionIdContext {
            config_transaction_id_expr: Some("x"),
            expr_eval: Some(&failing),
            ..TransactionIdContext::default()
        };
        let error = resolve(&ctx).unwrap_err();
        assert_eq!(
            error.message.as_deref(),
            Some("transaction id expression failed")
        );

        // callback missing
        let ctx = TransactionIdContext {
            config_transaction_id_expr: Some("x"),
            ..TransactionIdContext::default()
        };
        let error = resolve(&ctx).unwrap_err();
        assert_eq!(
            error.message.as_deref(),
            Some("transaction id expression callback is required")
        );

        // unterminated buffer (no NUL) → invalid result
        let unterminated = |buffer: &mut [u8; VALUE_LEN]| -> bool {
            *buffer = [b'x'; VALUE_LEN];
            true
        };
        let ctx = TransactionIdContext {
            config_transaction_id_expr: Some("x"),
            expr_eval: Some(&unterminated),
            ..TransactionIdContext::default()
        };
        let error = resolve(&ctx).unwrap_err();
        assert_eq!(
            error.message.as_deref(),
            Some("invalid transaction id expression result")
        );

        // whitespace-terminated expression result → invalid result
        let spaced = |buffer: &mut [u8; VALUE_LEN]| -> bool {
            let id = b"bad id \0";
            buffer[..id.len()].copy_from_slice(id);
            true
        };
        let ctx = TransactionIdContext {
            config_transaction_id_expr: Some("x"),
            expr_eval: Some(&spaced),
            ..TransactionIdContext::default()
        };
        let error = resolve(&ctx).unwrap_err();
        assert_eq!(
            error.message.as_deref(),
            Some("invalid transaction id expression result")
        );
    }

    #[test]
    fn header_path_uses_first_match() {
        let request_headers = [
            header("x-request-id", Some("from-header")),
            header("x-request-id", Some("ignored")),
        ];
        let ctx = TransactionIdContext {
            header_name: Some("X-Request-Id"),
            request_headers: Some(&request_headers),
            ..TransactionIdContext::default()
        };
        let result = resolve(&ctx).expect("header resolves");
        assert_eq!(result.source, TransactionIdSource::Header);
        assert_eq!(result.value_str(), Some("from-header"));

        // header name set but no such header → fall through to fallback
        let ctx = TransactionIdContext {
            header_name: Some("x-missing"),
            request_headers: Some(&request_headers),
            fallback_id: Some("fallback-id"),
            ..TransactionIdContext::default()
        };
        let result = resolve(&ctx).expect("fallback resolves");
        assert_eq!(result.source, TransactionIdSource::Fallback);

        // header present without a value → C copy_n failure
        let null_value = [header("x-request-id", None)];
        let ctx = TransactionIdContext {
            header_name: Some("x-request-id"),
            request_headers: Some(&null_value),
            ..TransactionIdContext::default()
        };
        let error = resolve(&ctx).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        assert_eq!(error.message.as_deref(), Some("invalid transaction id"));
    }

    #[test]
    fn source_names_match_c() {
        assert_eq!(source_name(TransactionIdSource::None), "none");
        assert_eq!(source_name(TransactionIdSource::Static), "static");
        assert_eq!(source_name(TransactionIdSource::Expr), "expr");
        assert_eq!(source_name(TransactionIdSource::Host), "host");
        assert_eq!(source_name(TransactionIdSource::Header), "header");
        assert_eq!(source_name(TransactionIdSource::Fallback), "fallback");
    }

    #[test]
    fn invalid_static_value_fails() {
        let ctx = TransactionIdContext {
            config_transaction_id: Some(" bad "),
            ..TransactionIdContext::default()
        };
        let error = resolve(&ctx).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        assert_eq!(error.message.as_deref(), Some("invalid transaction id"));
    }

    #[test]
    fn ids_with_nul_are_rejected_not_shortened() {
        // Intended deviation: C would accept "req-1" here.
        assert!(!validate("req-1\0evil"));
        let mut out = [b'Z'; 16];
        assert!(!copy("req-1\0evil", &mut out));
        assert_eq!(out[0], 0);
        let ctx = TransactionIdContext {
            host_request_id: Some("req-1\0evil"),
            ..TransactionIdContext::default()
        };
        assert_eq!(resolve(&ctx).unwrap_err().code, ErrorCode::InvalidConfig);
    }
}
