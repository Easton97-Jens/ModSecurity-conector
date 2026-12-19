//! Port of `common/src/event_jsonl.c` and
//! `common/include/msconnector/event_jsonl.h`: one event as a JSONL line,
//! and appending serialized events to a stream.
//!
//! Mapping decisions:
//! - The C `FILE *` stream is any [`Write`]; `fputs` and `fflush` with their
//!   `ferror` checks become `write_all` and `flush`.
//! - The C `error` pointer is optional (`None` is `NULL`). As in C a first
//!   error is sticky: it is never overwritten, and every later call fails
//!   without touching the stream.
//! - `serialized` is a byte slice instead of a C string.
//!
//! Intended deviation from C (crate NUL policy, fails closed):
//! [`file_write`] rejects a `serialized` that contains a NUL byte as
//! unavailable input. C writes the bytes before the NUL and reports success,
//! which leaves a line without its newline in the file.
//!
//! Not ported yet: `msconnector_event_file_close` (the `close(2)` result)
//! and `msconnector_open_private_event_file` (an `openat` walk with
//! `O_NOFOLLOW` per path component). `std` exposes neither.

use std::io::Write;

use crate::cbuf;
use crate::error::{Error, ErrorCode};
use crate::event::{self, Event, WriteOutcome};
use crate::event_protocol;

/// `source` of every error this module records.
const SOURCE: &str = "event_jsonl";

/// `event_stream_error`: record `code`/`message` unless an error is already
/// set; always `false`.
fn stream_error(error: Option<&mut Error>, code: ErrorCode, message: &str) -> bool {
    if let Some(error) = error.filter(|error| error.code == ErrorCode::None) {
        *error = Error::with(code, message, SOURCE);
    }
    false
}

/// An error is already recorded.
fn has_error(error: Option<&Error>) -> bool {
    error.is_some_and(|error| error.code != ErrorCode::None)
}

/// A failed line: `dst` holds an empty C string.
fn rejected(dst: &mut [u8], truncated: bool) -> WriteOutcome {
    dst[0] = 0;
    WriteOutcome {
        complete: false,
        truncated,
    }
}

/// `msconnector_event_write_jsonl_line`: the canonical JSON of `event`
/// ([`event_protocol::view`]) plus `'\n'`, as a C string in `dst`.
///
/// The original event is serialized first, so that the canonical view can
/// never hide a field the writer would reject. Every failure leaves an
/// empty C string in a non-empty `dst` and `complete` false: an empty
/// `dst` and no room for the newline report `truncated`; a lossy or
/// rejected serialization reports the writer's `truncated`. On success
/// `truncated` is the writer's flag for the canonical event.
#[must_use]
pub fn write_jsonl_line(event: Option<&Event<'_>>, dst: &mut [u8]) -> WriteOutcome {
    if dst.is_empty() {
        return WriteOutcome {
            complete: false,
            truncated: true,
        };
    }
    dst[0] = 0;
    let original = event::write_json_ex(event, dst);
    let canonical = if original.complete {
        event_protocol::view(event)
    } else {
        None
    };
    let Some(canonical) = canonical else {
        return rejected(dst, original.truncated);
    };
    let written = event::write_json_ex(Some(&canonical), dst);
    if !written.complete {
        return rejected(dst, written.truncated);
    }
    let len = cbuf::c_str(dst).len();
    if len + 1 >= dst.len() {
        return rejected(dst, true);
    }
    dst[len] = b'\n';
    dst[len + 1] = 0;
    written
}

/// `msconnector_event_file_write`: append `serialized` to `file` and flush.
///
/// Fails without writing when `error` already holds an error. A missing
/// stream and an empty (or NUL-containing) `serialized` record `Internal`;
/// a failed write or flush records `Io`.
pub fn file_write<W: Write + ?Sized>(
    file: Option<&mut W>,
    serialized: Option<&[u8]>,
    error: Option<&mut Error>,
) -> bool {
    if has_error(error.as_deref()) {
        return false;
    }
    let serialized = serialized.filter(|bytes| !bytes.is_empty() && !bytes.contains(&0));
    let (Some(file), Some(serialized)) = (file, serialized) else {
        return stream_error(
            error,
            ErrorCode::Internal,
            "event stream input is unavailable",
        );
    };
    if file
        .write_all(serialized)
        .and_then(|()| file.flush())
        .is_err()
    {
        return stream_error(error, ErrorCode::Io, "event stream write or flush failed");
    }
    true
}

/// `msconnector_event_write_jsonl_stream`: [`write_jsonl_line`] into
/// `scratch`, then [`file_write`].
///
/// Fails without writing when `error` already holds an error. A line that
/// cannot be built records `EventTooLarge` when the writer reported
/// `truncated`, otherwise `Internal`.
pub fn write_jsonl_stream<W: Write + ?Sized>(
    event: Option<&Event<'_>>,
    file: Option<&mut W>,
    scratch: &mut [u8],
    error: Option<&mut Error>,
) -> bool {
    if has_error(error.as_deref()) {
        return false;
    }
    let line = write_jsonl_line(event, scratch);
    if !line.complete {
        let code = if line.truncated {
            ErrorCode::EventTooLarge
        } else {
            ErrorCode::Internal
        };
        return stream_error(error, code, "event serialization failed");
    }
    file_write(file, Some(cbuf::c_str(scratch)), error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::Status;
    use std::io;

    fn event() -> Event<'static> {
        let mut event = Event::new();
        event.meta.event = Some("request_blocked");
        event.meta.message_id = Some("request_blocked");
        event.meta.connector = Some("nginx");
        event.decision.status = Status::Blocked;
        event.http.http_status = 403;
        event
    }

    fn line(event: Option<&Event<'_>>, size: usize) -> (WriteOutcome, Vec<u8>) {
        let mut dst = vec![0xAA; size];
        let outcome = write_jsonl_line(event, &mut dst);
        (outcome, cbuf::c_str(&dst).to_vec())
    }

    /// A writer whose write or flush fails.
    struct Failing {
        on_flush: bool,
    }

    impl Write for Failing {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.on_flush {
                Ok(buf.len())
            } else {
                Err(io::Error::other("write"))
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.on_flush {
                Err(io::Error::other("flush"))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn line_is_canonical_json_plus_newline() {
        let event = event();
        let (outcome, bytes) = line(Some(&event), 4096);
        assert!(outcome.complete && !outcome.truncated);
        let mut canonical = [0u8; 4096];
        let json =
            event::write_json_ex(event_protocol::view(Some(&event)).as_ref(), &mut canonical);
        assert!(json.complete);
        let mut expected = cbuf::c_str(&canonical).to_vec();
        expected.push(b'\n');
        assert_eq!(bytes, expected);
    }

    #[test]
    fn line_needs_room_for_the_newline() {
        let event = event();
        let (_, full) = line(Some(&event), 4096);
        let json_len = full.len() - 1;
        // JSON + '\n' + NUL fits exactly.
        assert!(line(Some(&event), json_len + 2).0.complete);
        // JSON + NUL fits, the newline does not.
        let (outcome, bytes) = line(Some(&event), json_len + 1);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert!(bytes.is_empty());
        // Not even the JSON fits.
        assert_eq!(
            line(Some(&event), json_len).0,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
    }

    #[test]
    fn missing_inputs() {
        assert_eq!(
            write_jsonl_line(Some(&event()), &mut []),
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert_eq!(
            line(None, 64),
            (
                WriteOutcome {
                    complete: false,
                    truncated: false
                },
                Vec::new()
            )
        );
    }

    #[test]
    fn rejected_event_leaves_an_empty_line() {
        let mut event = event();
        event.meta.connector = Some("a\0b");
        let (outcome, bytes) = line(Some(&event), 4096);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert!(bytes.is_empty());
    }

    #[test]
    fn source_truncation_is_reported_on_success() {
        let mut event = event();
        event.flags.truncated = 1;
        let (outcome, bytes) = line(Some(&event), 4096);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: true,
                truncated: true
            }
        );
        assert!(bytes.ends_with(b"\n"));
    }

    #[test]
    fn file_write_appends_and_flushes() {
        let mut out = Vec::new();
        let mut error = Error::new(ErrorCode::None);
        assert!(file_write(Some(&mut out), Some(b"{}\n"), Some(&mut error)));
        assert!(file_write(Some(&mut out), Some(b"{}\n"), None));
        assert_eq!(out, b"{}\n{}\n");
        assert_eq!(error.code, ErrorCode::None);
    }

    #[test]
    fn file_write_rejects_unavailable_input() {
        for serialized in [None, Some(&b""[..]), Some(&b"{}\0\n"[..])] {
            let mut out = Vec::new();
            let mut error = Error::new(ErrorCode::None);
            assert!(!file_write(Some(&mut out), serialized, Some(&mut error)));
            assert_eq!(
                error,
                Error::with(
                    ErrorCode::Internal,
                    "event stream input is unavailable",
                    SOURCE
                )
            );
            assert!(out.is_empty());
        }
        let mut error = Error::new(ErrorCode::None);
        assert!(!file_write::<Vec<u8>>(None, Some(b"{}"), Some(&mut error)));
        assert_eq!(error.code, ErrorCode::Internal);
    }

    #[test]
    fn write_and_flush_failures_are_io() {
        for on_flush in [false, true] {
            let mut error = Error::new(ErrorCode::None);
            assert!(!file_write(
                Some(&mut Failing { on_flush }),
                Some(b"{}"),
                Some(&mut error)
            ));
            assert_eq!(
                error,
                Error::with(ErrorCode::Io, "event stream write or flush failed", SOURCE)
            );
        }
    }

    #[test]
    fn first_error_is_sticky() {
        let mut out = Vec::new();
        let mut error = Error::with(ErrorCode::Io, "earlier", "runtime");
        assert!(!file_write(Some(&mut out), Some(b"{}"), Some(&mut error)));
        assert!(!write_jsonl_stream(
            Some(&event()),
            Some(&mut out),
            &mut [0; 4096],
            Some(&mut error)
        ));
        assert!(out.is_empty());
        assert_eq!(error, Error::with(ErrorCode::Io, "earlier", "runtime"));
        // A later failure does not replace the first one.
        let mut error = Error::new(ErrorCode::None);
        assert!(!file_write::<Vec<u8>>(None, Some(b"{}"), Some(&mut error)));
        assert!(!file_write(
            Some(&mut Failing { on_flush: false }),
            Some(b"{}"),
            Some(&mut error)
        ));
        assert_eq!(error.code, ErrorCode::Internal);
    }

    #[test]
    fn stream_writes_the_line() {
        let event = event();
        let mut out = Vec::new();
        let mut scratch = [0u8; 4096];
        let mut error = Error::new(ErrorCode::None);
        assert!(write_jsonl_stream(
            Some(&event),
            Some(&mut out),
            &mut scratch,
            Some(&mut error)
        ));
        assert_eq!(out, line(Some(&event), 4096).1);
        assert_eq!(error.code, ErrorCode::None);
    }

    #[test]
    fn stream_serialization_failures() {
        let event = event();
        let mut out = Vec::new();
        let mut error = Error::new(ErrorCode::None);
        assert!(!write_jsonl_stream(
            Some(&event),
            Some(&mut out),
            &mut [0; 8],
            Some(&mut error)
        ));
        assert_eq!(
            error,
            Error::with(
                ErrorCode::EventTooLarge,
                "event serialization failed",
                SOURCE
            )
        );
        let mut error = Error::new(ErrorCode::None);
        assert!(!write_jsonl_stream(
            None,
            Some(&mut out),
            &mut [0; 64],
            Some(&mut error)
        ));
        assert_eq!(
            error,
            Error::with(ErrorCode::Internal, "event serialization failed", SOURCE)
        );
        assert!(out.is_empty());
    }
}
