// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/http_status.c` and its header.
//!
//! Connector-neutral HTTP response status metadata. This table is common
//! metadata only; it does not change connector runtime behavior unless a
//! connector integrates it in a separate tested change. Unknown syntactically
//! valid status codes use safe fallback text; invalid status codes return
//! invalid-status fallback text.

/// `msconnector_http_status_class`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum HttpStatusClass {
    /// `MSCONNECTOR_HTTP_STATUS_CLASS_UNKNOWN`
    Unknown = 0,
    /// `MSCONNECTOR_HTTP_STATUS_CLASS_INFORMATIONAL`
    Informational = 1,
    /// `MSCONNECTOR_HTTP_STATUS_CLASS_SUCCESS`
    Success = 2,
    /// `MSCONNECTOR_HTTP_STATUS_CLASS_REDIRECTION`
    Redirection = 3,
    /// `MSCONNECTOR_HTTP_STATUS_CLASS_CLIENT_ERROR`
    ClientError = 4,
    /// `MSCONNECTOR_HTTP_STATUS_CLASS_SERVER_ERROR`
    ServerError = 5,
}

/// `msconnector_http_status_info`.
#[derive(Debug, Clone, Copy)]
pub struct HttpStatusInfo {
    /// The HTTP status code this row describes.
    pub status: i32,
    /// Canonical reason phrase.
    pub reason_phrase: &'static str,
    /// Connector-neutral default message.
    pub default_message: &'static str,
    /// Status class derived from the code range.
    pub status_class: HttpStatusClass,
    /// The status is suitable as a blocking response.
    pub suitable_for_blocking: bool,
}

const HTTP_STATUS_MIN: i32 = 100;
const HTTP_STATUS_MAX: i32 = 599;

const UNKNOWN_REASON_PHRASE: &str = "Unknown Status";
const INVALID_REASON_PHRASE: &str = "Invalid Status";
const UNKNOWN_DEFAULT_MESSAGE: &str = "HTTP status";
const INVALID_DEFAULT_MESSAGE: &str = "Invalid HTTP status";

const HTTP_STATUSES: [HttpStatusInfo; 23] = [
    HttpStatusInfo {
        status: 200,
        reason_phrase: "OK",
        default_message: "Request succeeded",
        status_class: HttpStatusClass::Success,
        suitable_for_blocking: false,
    },
    HttpStatusInfo {
        status: 302,
        reason_phrase: "Found",
        default_message: "Redirect response",
        status_class: HttpStatusClass::Redirection,
        suitable_for_blocking: false,
    },
    HttpStatusInfo {
        status: 400,
        reason_phrase: "Bad Request",
        default_message: "Bad request",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 401,
        reason_phrase: "Unauthorized",
        default_message: "Authentication required",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 403,
        reason_phrase: "Forbidden",
        default_message: "Request blocked",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 404,
        reason_phrase: "Not Found",
        default_message: "Resource not found",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 405,
        reason_phrase: "Method Not Allowed",
        default_message: "Method not allowed",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 406,
        reason_phrase: "Not Acceptable",
        default_message: "Request not acceptable",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 408,
        reason_phrase: "Request Timeout",
        default_message: "Request timeout",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 409,
        reason_phrase: "Conflict",
        default_message: "Request conflict",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 410,
        reason_phrase: "Gone",
        default_message: "Resource is gone",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 413,
        reason_phrase: "Payload Too Large",
        default_message: "Payload too large",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 415,
        reason_phrase: "Unsupported Media Type",
        default_message: "Unsupported media type",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 418,
        reason_phrase: "I'm a teapot",
        default_message: "Request cannot be processed",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 422,
        reason_phrase: "Unprocessable Content",
        default_message: "Unprocessable content",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 425,
        reason_phrase: "Too Early",
        default_message: "Request sent too early",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 429,
        reason_phrase: "Too Many Requests",
        default_message: "Too many requests",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 451,
        reason_phrase: "Unavailable For Legal Reasons",
        default_message: "Unavailable for legal reasons",
        status_class: HttpStatusClass::ClientError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 500,
        reason_phrase: "Internal Server Error",
        default_message: "Internal error",
        status_class: HttpStatusClass::ServerError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 501,
        reason_phrase: "Not Implemented",
        default_message: "Requested capability is not implemented",
        status_class: HttpStatusClass::ServerError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 502,
        reason_phrase: "Bad Gateway",
        default_message: "Bad gateway",
        status_class: HttpStatusClass::ServerError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 503,
        reason_phrase: "Service Unavailable",
        default_message: "Service unavailable",
        status_class: HttpStatusClass::ServerError,
        suitable_for_blocking: true,
    },
    HttpStatusInfo {
        status: 504,
        reason_phrase: "Gateway Timeout",
        default_message: "Gateway timeout",
        status_class: HttpStatusClass::ServerError,
        suitable_for_blocking: true,
    },
];

/// `msconnector_http_status_is_valid`.
#[must_use]
pub fn is_valid(status: i32) -> bool {
    (HTTP_STATUS_MIN..=HTTP_STATUS_MAX).contains(&status)
}

/// `msconnector_http_status_classify`.
#[must_use]
pub fn classify(status: i32) -> HttpStatusClass {
    if !is_valid(status) {
        return HttpStatusClass::Unknown;
    }
    if status < 200 {
        return HttpStatusClass::Informational;
    }
    if status < 300 {
        return HttpStatusClass::Success;
    }
    if status < 400 {
        return HttpStatusClass::Redirection;
    }
    if status < 500 {
        return HttpStatusClass::ClientError;
    }
    HttpStatusClass::ServerError
}

/// `msconnector_http_status_info_find`.
#[must_use]
pub fn info_find(status: i32) -> Option<&'static HttpStatusInfo> {
    HTTP_STATUSES.iter().find(|info| info.status == status)
}

/// `msconnector_http_status_reason_phrase`.
#[must_use]
pub fn reason_phrase(status: i32) -> &'static str {
    if !is_valid(status) {
        return INVALID_REASON_PHRASE;
    }
    info_find(status).map_or(UNKNOWN_REASON_PHRASE, |info| info.reason_phrase)
}

/// `msconnector_http_status_default_message`.
#[must_use]
pub fn default_message(status: i32) -> &'static str {
    if !is_valid(status) {
        return INVALID_DEFAULT_MESSAGE;
    }
    info_find(status).map_or(UNKNOWN_DEFAULT_MESSAGE, |info| info.default_message)
}

/// `msconnector_http_status_is_error`.
#[must_use]
pub fn is_error(status: i32) -> bool {
    matches!(
        classify(status),
        HttpStatusClass::ClientError | HttpStatusClass::ServerError
    )
}

/// `msconnector_http_status_is_block_response`.
#[must_use]
pub fn is_block_response(status: i32) -> bool {
    info_find(status).is_some_and(|info| info.suitable_for_blocking)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_c_entries() {
        let info = info_find(403).expect("403 in table");
        assert_eq!(info.reason_phrase, "Forbidden");
        assert_eq!(info.default_message, "Request blocked");
        assert!(info.suitable_for_blocking);

        let info = info_find(200).expect("200 in table");
        assert!(!info.suitable_for_blocking);
        assert_eq!(info.default_message, "Request succeeded");

        let info = info_find(503).expect("503 in table");
        assert_eq!(info.status_class, HttpStatusClass::ServerError);
        assert!(info.suitable_for_blocking);

        assert!(info_find(203).is_none());
        assert!(info_find(499).is_none());
    }

    #[test]
    fn validity_and_classification_boundaries() {
        assert!(!is_valid(99));
        assert!(is_valid(100));
        assert!(is_valid(599));
        assert!(!is_valid(600));
        assert!(!is_valid(0));
        assert!(!is_valid(-1));

        assert_eq!(classify(99), HttpStatusClass::Unknown);
        assert_eq!(classify(100), HttpStatusClass::Informational);
        assert_eq!(classify(199), HttpStatusClass::Informational);
        assert_eq!(classify(200), HttpStatusClass::Success);
        assert_eq!(classify(299), HttpStatusClass::Success);
        assert_eq!(classify(300), HttpStatusClass::Redirection);
        assert_eq!(classify(399), HttpStatusClass::Redirection);
        assert_eq!(classify(400), HttpStatusClass::ClientError);
        assert_eq!(classify(499), HttpStatusClass::ClientError);
        assert_eq!(classify(500), HttpStatusClass::ServerError);
        assert_eq!(classify(599), HttpStatusClass::ServerError);
        assert_eq!(classify(600), HttpStatusClass::Unknown);
    }

    #[test]
    fn fallback_texts_match_c() {
        assert_eq!(reason_phrase(99), "Invalid Status");
        assert_eq!(reason_phrase(203), "Unknown Status");
        assert_eq!(reason_phrase(403), "Forbidden");
        assert_eq!(default_message(99), "Invalid HTTP status");
        assert_eq!(default_message(203), "HTTP status");
        assert_eq!(default_message(503), "Service unavailable");
    }

    #[test]
    fn error_and_block_helpers() {
        assert!(is_error(400));
        assert!(is_error(500));
        assert!(!is_error(200));
        assert!(!is_error(302));
        assert!(!is_error(99));

        assert!(is_block_response(403));
        assert!(is_block_response(503));
        assert!(!is_block_response(200));
        assert!(!is_block_response(302));
        assert!(!is_block_response(499));
    }
}
