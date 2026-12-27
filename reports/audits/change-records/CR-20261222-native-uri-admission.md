# Change Record: CR-20261222-native-uri-admission

**Language:** English | [Deutsch](CR-20261222-native-uri-admission.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-native-uri-admission |
| Date (UTC) | 2026-12-22 |
| Base revision | `e0c1b2c342460c680bbe89a003821982eadad7b8` |

## Motivation and problem statement

HAProxy classified a request URI above its snapshot capacity as a technical `503`. The lighttpd module forwarded its oversized URI to Common Runtime and selected the configured technical error status. Both hosts can accept request lines above these connector metadata bounds.

## Acceptance criteria

- HAProxy accepts `8192` URI bytes and returns `414` for `8193` bytes before the native transaction starts. Its event identifies the transaction and protocol error, and the rejected request never reaches the backend.
- Lighttpd accepts `16383` URI bytes and returns `414` for `16384` bytes before native begin. Repeated callbacks retain the terminal state and cannot select a second response.
- Ordinary follow-up requests succeed. Already committed output and unrelated technical errors keep their existing failure behavior.

## Implementation decision and rationale

Check the HAProxy HTX URI length before allocating its header snapshot. Retain the protocol error in the existing decision structure. Generate the stream-based transaction ID before capture and select `414` in the existing guarded host-reply path only for this P1 protocol status.

Check lighttpd's mapped URI before Common native begin. Mark the existing request context as failed and record whether the host error response was selected. The existing response-start and retry guards then own subsequent callbacks.

## Changed files

- `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`
- `connectors/lighttpd/module/mod_msconnector.c`
- `docs/connectors/haproxy.md`, `docs/connectors/haproxy.de.md`, `docs/connectors/lighttpd.md`, `docs/connectors/lighttpd.de.md`
- This Change Record pair.

## Commands executed

- `rtk make -C connectors/haproxy build-htx-overlay` built the pinned HAProxy `3.2.28` host against system libModSecurity `3.0.14`. The source archive matched the checked-in SHA-256. The changed filter also compiled with GNU17, GNU23 and GNU2y under `-Wall -Wextra -Werror`.
- `rtk make -C connectors/lighttpd build-lighttpd-patched-host` built lighttpd `1.4.85` and the C17 module. The source archive matched the checked-in SHA-256.
- The isolated H1 checks passed both URI boundaries, ordinary follow-up requests, and HAProxy backend isolation and protocol event assertions.
- The run-private lighttpd fixture reused Framework's exact source extraction and passed with ASan/UBSan. It checked URI rejection before native begin, repeated callbacks, output commitment and a technical-error control.
- `test_native_128_byte_buffer_limit_applies_to_allow_and_evidence_writers` passed. `check-haproxy-htx-overlay`, `check-haproxy-common-adoption` and `check-lighttpd-common-adoption` passed.

- The run-private HAProxy caller check also passed with ASan/UBSan, covering one host response on repeat entry, the P1 URI status, and unrelated technical error shapes.
- Bilingual documentation, local links, the Change Record structure and final diff whitespace checks passed.

## Security impact

Length rejection occurs before engine processing and forwarding. HAProxy emits a bounded event with a host-derived transaction ID. Lighttpd keeps its terminal state and honors already committed output. Diagnostics contain fixed text rather than URI bytes.

## Runtime evidence

HAProxy `3.2.28` returned `200` and `414` for URI lengths `8192` and `8193`, respectively. Three accepted requests reached the loopback backend. The rejected request produced one correlated `MSCONN_EVENT_PROTOCOL_ERROR` with status `414` and an empty URI.

Patched lighttpd `1.4.85` returned `200` and `414` for URI lengths `16383` and `16384`, respectively. The ordinary follow-up returned `200`. Both runs used system libModSecurity `3.0.14` and validated a distinct `nobody:nogroup` identity before host start. Task-owned processes were stopped.

## Known limitations

The observations cover the selected local H1 fixtures. The HAProxy host headers require GNU extensions. An ISO C17 attempt failed on upstream `typeof` and `asm` before the native GNU-standard checks passed. The library used locally was `3.0.14`.

## Remaining risks

Broader connector and transport readiness remains governed by its own evidence. The selected URI admission changes require no new runtime configuration.

## Checks not run and rationale

H2/H3 traffic, the full connector matrix, and local integration against pinned libModSecurity `3.0.18` were outside the focused H1 validation.

## Final diff and review status

The scoped changes are prepared in the dedicated Parent worktree on branch `codex/native-uri-improvements-20261222`. The diff and delivery state are reviewed before publication.
