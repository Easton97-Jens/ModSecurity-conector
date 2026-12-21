// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/runtime_report.c` and
//! `common/include/msconnector/runtime_report.h`.
//!
//! One-line JSON runtime report with a fixed key order: `connector`, `case`,
//! `status`, `capability`, `artifact_result_json`,
//! `artifact_decision_jsonl`, `reason`.
//!
//! C semantics preserved byte for byte: every string field is JSON-escaped
//! into its own [`FIELD_SIZE`]-byte buffer (an escape that does not fit
//! marks the report truncated and the field is cut, as in C), and the
//! result is written into `dst` like `snprintf`, including truncated output
//! and the NUL terminator. A missing field (C NULL) is written as an empty
//! string.
//!
//! Crate NUL policy: a field with a NUL byte is rejected — nothing is
//! written and the outcome is incomplete but not truncated. C would write
//! only the part before the NUL.

use crate::cbuf;
use crate::json_escape;
use crate::status::Status;

/// `FIELD_SIZE`: escape buffer per string field, including its NUL.
pub const FIELD_SIZE: usize = 160;

/// `msconnector_runtime_report`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeReport<'a> {
    /// Connector name.
    pub connector: Option<&'a str>,
    /// Test case name.
    pub case_name: Option<&'a str>,
    /// Outcome status.
    pub status: Status,
    /// Capability under test.
    pub capability: Option<&'a str>,
    /// Path of the result JSON artifact.
    pub artifact_result_json: Option<&'a str>,
    /// Path of the decision JSONL artifact.
    pub artifact_decision_jsonl: Option<&'a str>,
    /// Free-text reason.
    pub reason: Option<&'a str>,
}

impl Default for RuntimeReport<'_> {
    /// `msconnector_runtime_report_init`: every string `None`, status
    /// `Unsupported`.
    fn default() -> Self {
        Self {
            connector: None,
            case_name: None,
            status: Status::Unsupported,
            capability: None,
            artifact_result_json: None,
            artifact_decision_jsonl: None,
            reason: None,
        }
    }
}

/// Outcome of [`write_json`], mirroring the C return value and the
/// `truncated` out-flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteOutcome {
    /// C return value: `true` only for a complete, untruncated report.
    pub complete: bool,
    /// C `truncated`: a field or the whole report did not fit.
    pub truncated: bool,
}

/// Escape one field into a fixed C buffer (`escape_report_field`); returns
/// the escaped C string and whether the escape was truncated.
fn escape_field(field: Option<&str>, buffer: &mut [u8; FIELD_SIZE]) -> (Vec<u8>, bool) {
    let needed = json_escape::escape(field.map(str::as_bytes), buffer);
    (cbuf::c_str(buffer).to_vec(), needed >= FIELD_SIZE)
}

/// `msconnector_runtime_report_write_json`.
///
/// `dst[0]` is set to NUL first. A missing report or an empty `dst` writes
/// nothing and returns an incomplete, untruncated outcome (C return 0,
/// `truncated` 0).
#[must_use]
pub fn write_json(report: Option<&RuntimeReport>, dst: &mut [u8]) -> WriteOutcome {
    const FAILED: WriteOutcome = WriteOutcome {
        complete: false,
        truncated: false,
    };
    if let Some(first) = dst.first_mut() {
        *first = 0;
    }
    let Some(report) = report else {
        return FAILED;
    };
    if dst.is_empty() {
        return FAILED;
    }
    let fields = [
        report.connector,
        report.case_name,
        report.capability,
        report.artifact_result_json,
        report.artifact_decision_jsonl,
        report.reason,
    ];
    if fields.iter().flatten().any(|field| field.contains('\0')) {
        return FAILED;
    }

    let mut truncated = false;
    let mut escaped = Vec::with_capacity(fields.len());
    for field in fields {
        let mut buffer = [0u8; FIELD_SIZE];
        let (text, cut) = escape_field(field, &mut buffer);
        truncated |= cut;
        escaped.push(text);
    }

    let mut json = Vec::new();
    json.extend_from_slice(b"{\"connector\":\"");
    json.extend_from_slice(&escaped[0]);
    json.extend_from_slice(b"\",\"case\":\"");
    json.extend_from_slice(&escaped[1]);
    json.extend_from_slice(b"\",\"status\":\"");
    json.extend_from_slice(report.status.name().as_bytes());
    json.extend_from_slice(b"\",\"capability\":\"");
    json.extend_from_slice(&escaped[2]);
    json.extend_from_slice(b"\",\"artifact_result_json\":\"");
    json.extend_from_slice(&escaped[3]);
    json.extend_from_slice(b"\",\"artifact_decision_jsonl\":\"");
    json.extend_from_slice(&escaped[4]);
    json.extend_from_slice(b"\",\"reason\":\"");
    json.extend_from_slice(&escaped[5]);
    json.extend_from_slice(b"\"}");

    truncated |= cbuf::snprintf(dst, &json);
    WriteOutcome {
        complete: !truncated,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(dst: &[u8]) -> &str {
        std::str::from_utf8(cbuf::c_str(dst)).expect("utf-8")
    }

    #[test]
    fn default_is_unsupported_with_empty_fields() {
        let mut dst = [0u8; 256];
        let outcome = write_json(Some(&RuntimeReport::default()), &mut dst);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: true,
                truncated: false
            }
        );
        assert_eq!(
            written(&dst),
            "{\"connector\":\"\",\"case\":\"\",\"status\":\"unsupported\",\"capability\":\"\",\
             \"artifact_result_json\":\"\",\"artifact_decision_jsonl\":\"\",\"reason\":\"\"}"
        );
    }

    #[test]
    fn fields_are_escaped_in_key_order() {
        let report = RuntimeReport {
            connector: Some("nginx"),
            case_name: Some("p1 \"deny\""),
            status: Status::Blocked,
            capability: Some("request-headers"),
            artifact_result_json: Some("result.json"),
            artifact_decision_jsonl: Some("decision.jsonl"),
            reason: Some("line1\nline2"),
        };
        let mut dst = [0u8; 512];
        assert!(write_json(Some(&report), &mut dst).complete);
        assert_eq!(
            written(&dst),
            "{\"connector\":\"nginx\",\"case\":\"p1 \\\"deny\\\"\",\"status\":\"blocked\",\
             \"capability\":\"request-headers\",\"artifact_result_json\":\"result.json\",\
             \"artifact_decision_jsonl\":\"decision.jsonl\",\"reason\":\"line1\\nline2\"}"
        );
    }

    #[test]
    fn small_destination_is_truncated_like_snprintf() {
        let mut dst = [b'Z'; 16];
        let outcome = write_json(Some(&RuntimeReport::default()), &mut dst);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        // 15 characters plus the NUL terminator, as snprintf writes them.
        assert_eq!(&dst, b"{\"connector\":\"\"\0");
    }

    #[test]
    fn long_field_is_cut_and_marks_truncation() {
        let long = "x".repeat(FIELD_SIZE);
        let report = RuntimeReport {
            reason: Some(&long),
            ..RuntimeReport::default()
        };
        let mut dst = [0u8; 1024];
        let outcome = write_json(Some(&report), &mut dst);
        assert!(outcome.truncated && !outcome.complete);
        // The field keeps FIELD_SIZE - 1 bytes, as the C escape buffer does.
        let text = written(&dst);
        assert!(text.contains(&format!("\"reason\":\"{}\"}}", "x".repeat(FIELD_SIZE - 1))));
    }

    #[test]
    fn missing_report_or_destination_fails_untruncated() {
        let mut dst = [b'Z'; 8];
        assert_eq!(
            write_json(None, &mut dst),
            WriteOutcome {
                complete: false,
                truncated: false
            }
        );
        assert_eq!(dst[0], 0);
        let mut empty: [u8; 0] = [];
        assert!(!write_json(Some(&RuntimeReport::default()), &mut empty).complete);
    }

    #[test]
    fn field_with_nul_is_rejected() {
        // Intended deviation: C would write only "ng".
        let report = RuntimeReport {
            connector: Some("ng\0x"),
            ..RuntimeReport::default()
        };
        let mut dst = [b'Z'; 256];
        let outcome = write_json(Some(&report), &mut dst);
        assert!(!outcome.complete && !outcome.truncated);
        assert_eq!(dst[0], 0);
    }
}
