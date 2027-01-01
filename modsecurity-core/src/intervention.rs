// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/intervention.c` and
//! `common/include/msconnector/intervention.h`.
//!
//! The connector-neutral view of one native intervention, the exact
//! libModSecurity body-limit signatures and the mapping of a disruptive
//! intervention onto the host status.
//!
//! Mapping decisions:
//! - `disruptive` and `status` stay `i32`, and the body-limit predicates take
//!   the C `int` flags, because C compares them exactly: the request-body
//!   check accepts any non-zero `disruptive`, the response-body check only
//!   `disruptive == 1`, `response_append_active == 1` and
//!   `response_body_eos == 0`.
//! - C's borrowed `redirect_url`, `log_message` and `rule_id` pointers map to
//!   `Option<&str>` (`None` is C `NULL`); a NULL intervention pointer maps to
//!   `None`.
//!
//! Intended deviations from C (crate NUL policy, all fail closed):
//! - [`has_redirect_url`] rejects a URL that contains a NUL byte. C reads only
//!   the first byte, so `"/x\0y"` is a redirect in C (to `"/x"`); here it is
//!   not, so [`normalize_status`] picks a block status instead of a redirect.
//!   A leading NUL (`"\0x"`) is "no redirect" in both.
//! - The request-body-limit signature compares the whole log message, so
//!   [`REQUEST_BODY_LIMIT_REJECTION_LOG`] followed by a NUL and more bytes is
//!   not the signature (C's `strcmp` stops at the NUL and would accept it).
//! - The response-body-limit signature treats a rule id that starts with a
//!   NUL (`"\0x"`) as present, not as the empty id C sees.

use crate::block_statuses;
use crate::phase::Phase;

/// `MSCONNECTOR_REQUEST_BODY_LIMIT_REJECTION_LOG`: the exact log message
/// libModSecurity sets for `SecRequestBodyLimitAction Reject` in phase 2.
pub const REQUEST_BODY_LIMIT_REJECTION_LOG: &str =
    "Request body limit is marked to reject the request";

/// `MSCONNECTOR_RESPONSE_BODY_LIMIT_REJECTION_LOG`. C defines it but does not
/// use it: the response-body signature deliberately ignores the log prose.
pub const RESPONSE_BODY_LIMIT_REJECTION_LOG: &str =
    "Response body limit is marked to reject the request";

/// `msconnector_intervention`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Intervention<'a> {
    /// C `int disruptive`; [`make`] normalizes it to `0`/`1`.
    pub disruptive: i32,
    /// C `int status`; [`make`] forces `0` for a non-disruptive intervention.
    pub status: i32,
    /// Borrowed C `redirect_url`; `None` is `NULL`.
    pub redirect_url: Option<&'a str>,
    /// Borrowed C `log_message`; `None` is `NULL`.
    pub log_message: Option<&'a str>,
}

/// `msconnector_intervention_make`: `disruptive` becomes `0`/`1`, `status` is
/// kept only for a disruptive intervention (`0` otherwise), the strings are
/// borrowed unchanged.
#[must_use]
pub const fn make<'a>(
    disruptive: i32,
    status: i32,
    redirect_url: Option<&'a str>,
    log_message: Option<&'a str>,
) -> Intervention<'a> {
    let disruptive = (disruptive != 0) as i32;
    Intervention {
        disruptive,
        status: if disruptive != 0 { status } else { 0 },
        redirect_url,
        log_message,
    }
}

/// `msconnector_intervention_none`: `make(0, 0, NULL, NULL)`.
#[must_use]
pub const fn none() -> Intervention<'static> {
    make(0, 0, None, None)
}

/// `msconnector_intervention_is_disruptive`: a non-NULL intervention with a
/// non-zero `disruptive` field.
#[must_use]
pub const fn is_disruptive(intervention: Option<&Intervention>) -> bool {
    matches!(intervention, Some(intervention) if intervention.disruptive != 0)
}

/// `msconnector_intervention_has_redirect_url`: a non-NULL, non-empty URL.
///
/// Intended deviation: a URL that contains a NUL byte is not a redirect URL
/// (see the module documentation).
#[must_use]
pub fn has_redirect_url(redirect_url: Option<&str>) -> bool {
    redirect_url.is_some_and(|url| !url.is_empty() && !url.as_bytes().contains(&0))
}

/// `msconnector_intervention_is_request_body_limit_rejection`: libModSecurity's
/// exact P2 request-body-limit reject shape: disruptive (any non-zero value),
/// [`Phase::RequestBody`], status exactly `403` or `413`, no redirect URL
/// (`None`; an empty URL does not count as absent) and a log message equal
/// to [`REQUEST_BODY_LIMIT_REJECTION_LOG`].
#[must_use]
pub fn is_request_body_limit_rejection(phase: Phase, intervention: Option<&Intervention>) -> bool {
    intervention.is_some_and(|intervention| {
        intervention.disruptive != 0
            && phase == Phase::RequestBody
            && (intervention.status == 403 || intervention.status == 413)
            && intervention.redirect_url.is_none()
            && intervention.log_message == Some(REQUEST_BODY_LIMIT_REJECTION_LOG)
    })
}

/// `msconnector_intervention_is_response_body_limit_rejection`: a native
/// reject at the explicit response-append boundary: `response_append_active`
/// exactly `1`, `response_body_eos` exactly `0`, `disruptive` exactly `1`,
/// [`Phase::ResponseBody`], status exactly `403`, no redirect URL (`None`)
/// and no rule id (`None` or empty). The log message is not inspected.
#[must_use]
pub fn is_response_body_limit_rejection(
    phase: Phase,
    intervention: Option<&Intervention>,
    rule_id: Option<&str>,
    response_append_active: i32,
    response_body_eos: i32,
) -> bool {
    response_append_active == 1
        && response_body_eos == 0
        && intervention.is_some_and(|intervention| {
            intervention.disruptive == 1
                && phase == Phase::ResponseBody
                && intervention.status == 403
                && intervention.redirect_url.is_none()
        })
        && rule_id.is_none_or(str::is_empty)
}

/// `msconnector_intervention_normalize_status`: with a redirect URL (see
/// [`has_redirect_url`]) a `3xx` status is kept and anything else becomes
/// `302`; otherwise an allowed block status is kept, then
/// `default_block_status` if it is allowed, else
/// [`block_statuses::DEFAULT_BLOCK_STATUS`] (`403`).
#[must_use]
pub fn normalize_status(
    redirect_url: Option<&str>,
    requested_status: i32,
    default_block_status: i32,
) -> i32 {
    if has_redirect_url(redirect_url) {
        return if (300..400).contains(&requested_status) {
            requested_status
        } else {
            302
        };
    }
    if block_statuses::is_allowed(requested_status) {
        return requested_status;
    }
    if block_statuses::is_allowed(default_block_status) {
        default_block_status
    } else {
        block_statuses::DEFAULT_BLOCK_STATUS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_PHASES: [Phase; 7] = [
        Phase::Connection,
        Phase::Uri,
        Phase::RequestHeaders,
        Phase::RequestBody,
        Phase::ResponseHeaders,
        Phase::ResponseBody,
        Phase::Logging,
    ];

    fn raw(disruptive: i32, status: i32) -> Intervention<'static> {
        Intervention {
            disruptive,
            status,
            redirect_url: None,
            log_message: None,
        }
    }

    #[test]
    fn constants_match_c_header() {
        assert_eq!(
            REQUEST_BODY_LIMIT_REJECTION_LOG,
            "Request body limit is marked to reject the request"
        );
        assert_eq!(
            RESPONSE_BODY_LIMIT_REJECTION_LOG,
            "Response body limit is marked to reject the request"
        );
    }

    #[test]
    fn make_normalizes_disruptive_and_status() {
        let it = make(7, 451, Some("/x"), Some("log"));
        assert_eq!(it.disruptive, 1);
        assert_eq!(it.status, 451);
        assert_eq!(it.redirect_url, Some("/x"));
        assert_eq!(it.log_message, Some("log"));

        let it = make(-1, 403, None, None);
        assert_eq!((it.disruptive, it.status), (1, 403));

        // Not disruptive: status is forced to 0, strings are still kept.
        let it = make(0, 403, Some("/x"), Some("log"));
        assert_eq!((it.disruptive, it.status), (0, 0));
        assert_eq!(it.redirect_url, Some("/x"));
        assert_eq!(it.log_message, Some("log"));

        assert_eq!(none(), raw(0, 0));
    }

    #[test]
    fn is_disruptive_matches_c() {
        assert!(!is_disruptive(None));
        assert!(!is_disruptive(Some(&raw(0, 403))));
        assert!(is_disruptive(Some(&raw(1, 0))));
        assert!(is_disruptive(Some(&raw(2, 0))));
        assert!(is_disruptive(Some(&raw(-1, 0))));
    }

    #[test]
    fn has_redirect_url_matches_c() {
        assert!(!has_redirect_url(None));
        assert!(!has_redirect_url(Some("")));
        assert!(has_redirect_url(Some("/")));
        assert!(has_redirect_url(Some("https://example.test/blocked")));
    }

    #[test]
    fn redirect_url_with_nul_is_rejected() {
        // Leading NUL: C sees "" as well.
        assert!(!has_redirect_url(Some("\0/x")));
        // Intended deviation: C returns 1 here and would redirect to "/x".
        assert!(!has_redirect_url(Some("/x\0y")));
        assert_eq!(normalize_status(Some("/x\0y"), 301, 403), 403);
    }

    #[test]
    fn request_body_limit_signature_is_exact() {
        let signature = |disruptive, status| Intervention {
            disruptive,
            status,
            redirect_url: None,
            log_message: Some(REQUEST_BODY_LIMIT_REJECTION_LOG),
        };
        assert!(is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&signature(1, 403))
        ));
        assert!(is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&signature(1, 413))
        ));
        // Any non-zero disruptive value counts (C `!= 0`).
        assert!(is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&signature(2, 413))
        ));
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&signature(0, 403))
        ));
        for status in [0, 400, 402, 404, 412, 414, 500] {
            assert!(!is_request_body_limit_rejection(
                Phase::RequestBody,
                Some(&signature(1, status))
            ));
        }
        for phase in ALL_PHASES {
            assert_eq!(
                is_request_body_limit_rejection(phase, Some(&signature(1, 403))),
                phase == Phase::RequestBody
            );
        }
        assert!(!is_request_body_limit_rejection(Phase::RequestBody, None));

        // An empty redirect URL is still a non-NULL pointer in C.
        let mut with_url = signature(1, 403);
        with_url.redirect_url = Some("");
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&with_url)
        ));

        let mut other_log = signature(1, 403);
        other_log.log_message = Some("Request body limit is marked to reject the request.");
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&other_log)
        ));
        other_log.log_message = None;
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&other_log)
        ));
        other_log.log_message = Some(RESPONSE_BODY_LIMIT_REJECTION_LOG);
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&other_log)
        ));
    }

    #[test]
    fn request_body_limit_log_with_nul_is_not_the_signature() {
        // Intended deviation: C's strcmp stops at the NUL and returns 1.
        let it = Intervention {
            disruptive: 1,
            status: 413,
            redirect_url: None,
            log_message: Some("Request body limit is marked to reject the request\0x"),
        };
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&it)
        ));
    }

    #[test]
    fn response_body_limit_signature_is_exact() {
        let it = raw(1, 403);
        let ok = is_response_body_limit_rejection;
        assert!(ok(Phase::ResponseBody, Some(&it), None, 1, 0));
        assert!(ok(Phase::ResponseBody, Some(&it), Some(""), 1, 0));
        // Log prose is not part of the contract.
        let mut logged = it;
        logged.log_message = Some("anything");
        assert!(ok(Phase::ResponseBody, Some(&logged), None, 1, 0));

        // Exact int comparisons: 2 is not 1, 1 is not 0.
        assert!(!ok(Phase::ResponseBody, Some(&it), None, 2, 0));
        assert!(!ok(Phase::ResponseBody, Some(&it), None, 0, 0));
        assert!(!ok(Phase::ResponseBody, Some(&it), None, 1, 1));
        assert!(!ok(Phase::ResponseBody, Some(&it), None, 1, -1));
        assert!(!ok(Phase::ResponseBody, Some(&raw(2, 403)), None, 1, 0));
        assert!(!ok(Phase::ResponseBody, Some(&raw(0, 403)), None, 1, 0));
        assert!(!ok(Phase::ResponseBody, Some(&raw(1, 413)), None, 1, 0));
        assert!(!ok(Phase::ResponseBody, None, None, 1, 0));
        assert!(!ok(Phase::ResponseBody, Some(&it), Some("942100"), 1, 0));
        for phase in ALL_PHASES {
            assert_eq!(
                ok(phase, Some(&it), None, 1, 0),
                phase == Phase::ResponseBody
            );
        }
        let mut redirect = it;
        redirect.redirect_url = Some("");
        assert!(!ok(Phase::ResponseBody, Some(&redirect), None, 1, 0));
    }

    #[test]
    fn response_body_limit_rule_id_with_leading_nul_is_present() {
        // Intended deviation: C sees "" and returns 1.
        assert!(!is_response_body_limit_rejection(
            Phase::ResponseBody,
            Some(&raw(1, 403)),
            Some("\0x"),
            1,
            0
        ));
    }

    #[test]
    fn normalize_status_matches_c() {
        // Redirects keep 3xx, else 302.
        assert_eq!(normalize_status(Some("/x"), 301, 403), 301);
        assert_eq!(normalize_status(Some("/x"), 300, 403), 300);
        assert_eq!(normalize_status(Some("/x"), 399, 403), 399);
        assert_eq!(normalize_status(Some("/x"), 400, 403), 302);
        assert_eq!(normalize_status(Some("/x"), 299, 403), 302);
        assert_eq!(normalize_status(Some("/x"), 0, 403), 302);
        assert_eq!(normalize_status(Some("/x"), -1, 403), 302);
        // An empty URL is not a redirect.
        assert_eq!(normalize_status(Some(""), 301, 403), 403);
        assert_eq!(normalize_status(None, 301, 403), 403);
        // Allowed block statuses are kept.
        assert_eq!(normalize_status(None, 403, 503), 403);
        assert_eq!(normalize_status(None, 429, 403), 429);
        assert_eq!(normalize_status(None, 503, 403), 503);
        // Otherwise the default block status if allowed, else 403.
        assert_eq!(normalize_status(None, 200, 503), 503);
        assert_eq!(normalize_status(None, 0, 401), 401);
        assert_eq!(normalize_status(None, 200, 200), 403);
        assert_eq!(normalize_status(None, 499, 0), 403);
        assert_eq!(normalize_status(None, 700, -1), 403);
    }

    #[test]
    fn framework_original_redirect_vectors() {
        assert!(!has_redirect_url(None));
        assert!(!has_redirect_url(Some("")));
        assert!(has_redirect_url(Some("/blocked")));
    }

    #[test]
    fn framework_original_status_vectors() {
        assert_eq!(normalize_status(None, 403, 451), 403);
        assert_eq!(normalize_status(None, 429, 451), 429);
        assert_eq!(normalize_status(None, 200, 451), 451);
        assert_eq!(normalize_status(None, 204, 451), 451);
        assert_eq!(normalize_status(None, 299, 451), 451);
        assert_eq!(normalize_status(None, 302, 451), 451);
        assert_eq!(normalize_status(None, 600, 451), 451);
        assert_eq!(normalize_status(None, 200, 299), 403);

        assert_eq!(normalize_status(Some("/blocked"), 301, 451), 301);
        assert_eq!(normalize_status(Some("/blocked"), 399, 451), 399);
        assert_eq!(normalize_status(Some("/blocked"), 200, 451), 302);
        assert_eq!(normalize_status(Some("/blocked"), 204, 451), 302);
        assert_eq!(normalize_status(Some("/blocked"), 299, 451), 302);
        assert_eq!(normalize_status(Some("/blocked"), 600, 451), 302);
    }

    #[test]
    fn framework_original_request_body_limit_vectors() {
        let native_request_body_limit = make(1, 403, None, Some(REQUEST_BODY_LIMIT_REJECTION_LOG));
        let native_request_body_limit_with_url =
            make(1, 403, Some(""), Some(REQUEST_BODY_LIMIT_REJECTION_LOG));
        let native_request_body_limit_with_status =
            make(1, 413, None, Some(REQUEST_BODY_LIMIT_REJECTION_LOG));
        let native_request_body_limit_with_log =
            make(1, 403, None, Some("ordinary rule intervention"));

        assert!(is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&native_request_body_limit)
        ));
        assert!(!is_request_body_limit_rejection(
            Phase::RequestHeaders,
            Some(&native_request_body_limit)
        ));
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&native_request_body_limit_with_url)
        ));
        assert!(is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&native_request_body_limit_with_status)
        ));
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&native_request_body_limit_with_log)
        ));

        let mut request_bad_status = native_request_body_limit;
        request_bad_status.status = 451;
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&request_bad_status)
        ));
        request_bad_status.status = 403;
        request_bad_status.disruptive = 0;
        assert!(!is_request_body_limit_rejection(
            Phase::RequestBody,
            Some(&request_bad_status)
        ));
    }

    #[test]
    fn framework_original_response_body_limit_vectors() {
        let mut limit = make(1, 403, None, None);
        let messages = [
            Some(RESPONSE_BODY_LIMIT_REJECTION_LOG),
            Some("changed engine diagnostic"),
            Some(""),
            None,
        ];
        let check = is_response_body_limit_rejection;

        for message in messages {
            limit.log_message = message;
            assert!(check(Phase::ResponseBody, Some(&limit), None, 1, 0));
        }
        assert!(check(Phase::ResponseBody, Some(&limit), Some(""), 1, 0));
        assert!(!check(Phase::RequestBody, Some(&limit), None, 1, 0));
        assert!(!check(Phase::ResponseBody, None, None, 1, 0));
        assert!(!check(
            Phase::ResponseBody,
            Some(&limit),
            Some("910001"),
            1,
            0
        ));
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 0, 0));
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 1, 1));
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 2, 0));
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 1, 2));
        limit.redirect_url = Some("");
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 1, 0));
        limit.redirect_url = Some("/redirect");
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 1, 0));
        limit.redirect_url = None;
        limit.status = 413;
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 1, 0));
        limit.status = 403;
        limit.disruptive = 0;
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 1, 0));
        limit.disruptive = 2;
        assert!(!check(Phase::ResponseBody, Some(&limit), None, 1, 0));
    }
}
