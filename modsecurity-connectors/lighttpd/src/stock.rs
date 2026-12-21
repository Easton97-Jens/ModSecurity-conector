// SPDX-License-Identifier: Apache-2.0
//! Upstream response-head handling for the stock lighttpd sidecar.

/// How the sidecar handles a parsed upstream response head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseDisposition {
    /// Forward informational headers and continue reading upstream headers.
    Interim,
    /// Begin final response processing with the applicable body policy.
    Final {
        /// Whether the response may contain a body under the status and method.
        body_allowed: bool,
    },
}

/// Classifies a parsed response head. Upgrades and invalid status codes are
/// refused. The HTTP parser remains responsible for framing and header checks.
#[must_use]
pub fn response_disposition(
    request_method: &str,
    status: u16,
    upgrade: bool,
) -> Option<ResponseDisposition> {
    if upgrade || status == 101 || !(100..=599).contains(&status) {
        return None;
    }
    if status < 200 {
        return Some(ResponseDisposition::Interim);
    }
    Some(ResponseDisposition::Final {
        body_allowed: request_method != "HEAD" && status != 204 && status != 304,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_interim_upgrade_and_final_body_handling() {
        assert_eq!(response_disposition("GET", 101, false), None);
        assert_eq!(response_disposition("GET", 200, true), None);
        assert_eq!(
            response_disposition("GET", 103, false),
            Some(ResponseDisposition::Interim)
        );
        for (method, status) in [("HEAD", 200), ("GET", 204), ("GET", 304)] {
            assert_eq!(
                response_disposition(method, status, false),
                Some(ResponseDisposition::Final {
                    body_allowed: false
                })
            );
        }
        assert_eq!(
            response_disposition("GET", 200, false),
            Some(ResponseDisposition::Final { body_allowed: true })
        );
    }
}
