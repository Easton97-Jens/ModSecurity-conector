# Change Record: CR-20261211-lighttpd-response-client-abort

**Language:** English | [Deutsch](CR-20261211-lighttpd-response-client-abort.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-lighttpd-response-client-abort |
| Date (UTC) | 2026-12-11 |
| Base revision | `970202851979f940746632f5fefb1ed41da26748` |

## Motivation and problem statement

During an idle upstream response, a Stock sidecar worker did not observe a
client reset until its exchange deadline. The upstream socket stayed open
despite the client having gone away.

## Acceptance criteria

- Close the upstream promptly after a client reset while awaiting response
  headers or body.
- Record cancellation for that transaction without a fabricated P4 EOS or rule
  decision; leave a subsequent exchange healthy.
- Preserve a complete response when the client only half-closes its request
  direction.

## Implementation decision and rationale

While waiting for upstream connect, read, or write readiness during response
handling, poll the client socket for errors as well. A clean client half-close
is not a cancellation; after a harmless hangup, short upstream waits recheck
the client for a later reset. Latch a confirmed reset so that a later deadline
does not replace its client-cancel classification. The normal exchange cleanup
closes the upstream without finishing the response body or sending a final
chunk after cancellation. One poll iteration, descriptor setup, and client
event handling are separate helpers to keep the deadline and precedence logic
reviewable.

## Changed files

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md` and `README.de.md`
- This English/German Change Record pair.

## Commands executed

- The Stock sidecar compiled with C17, `-Wall -Wextra -Werror`, and the pinned
  ModSecurity SDK. Its source was unchanged between the initial test base
  `d77b6d3a` and this PR's base.
- The new Framework loopback test failed in both stalled-response cases against
  the old sidecar binary: the backend did not see EOF within two seconds of the
  client reset. The same test passed against the changed binary, both while
  waiting for response headers and after a delivered prefix.
- The changed binary passed the targeted reset and request-half-close tests
  (2/2). The reset test correlates the backend request ID with one terminal
  client-cancel event, checks `eos_seen=false`, excludes a timeout and P4 rule
  decision for that transaction, and verifies a healthy following request.
- The separate service-UID component method passed (1/1) in a short-lived,
  root-owned, non-sticky runtime fixture. The fixture was removed afterward.
- An initial broad Stock module run passed 76 of 77 methods; one C harness
  initializer then failed compilation due to the expanded deadline struct.
  Its two affected C harness methods passed after the initializer correction.
  The repeated broad module run passed 77/77 with no skip in 83.815 seconds.
  Together with the separate service-UID method, all 78 methods passed.
- After the poll-helper refactor, the sidecar rebuilt with the same strict C
  flags. The targeted reset/half-close methods passed 2/2, the broad module
  passed 77/77 in 69.281 seconds without skips, and the separate service-UID
  method passed 1/1. Its short-lived runtime fixture was removed.
- SonarCloud on pre-correction PR head `4d7df3d6` reported a possible null
  dereference and a missing pointer-to-const qualifier. The socket-error helper
  now handles a null monitor, and read-only poll setup takes a const monitor.
  The revised C17 build passed; explicit class selection ran 77/77 methods in
  69.100 seconds without skips, followed by service-UID method 1/1. Its
  root-owned `/run` fixture was removed.
- SonarCloud on rebased PR head `da013144` found another possible null
  dereference in client poll setup. Poll setup and cancellation now explicitly
  handle a missing optional monitor, as does the final wait condition. The
  strict C17 rebuild and both targeted reset/half-close methods passed (2/2).
  The repeated private-root module passed 77/77 in 66.643 seconds without
  skips; the separate service-UID method passed 1/1 in 6.361 seconds. The
  short-lived `/run` fixture was removed and port 8080 was free afterward.
- The corrected source on PR head `1e4f08c2` passed the SonarCloud main
  Quality Gate with zero new issues and zero open hotspots. After synchronizing
  with Parent master and its Framework pin `b24dbe79`, the strict C17 sidecar
  build and the Stock module passed again: 77 methods passed, one service-UID
  method was skipped in this private test environment. That method had passed
  separately on the earlier exact source revision as recorded above.

## Security impact

The fix releases the upstream and worker after an observed client reset rather
than retaining them until the exchange timeout. It does not relax request
framing, response limits, rule decisions, or the one-exchange connection model.

## Runtime evidence

The loopback tests observed real backend EOF and correlated sidecar events on
the changed binary. They are sidecar component evidence, not a qualified Stock
lighttpd host run.

## Known limitations

The official Stock host run requires independent operator attestation of the
exact host and sidecar artifacts. Patched host qualification has a separate
protected-runtime prerequisite. Neither host result is claimed here.

## Remaining risks

The test covers a reset while waiting for headers or body and a clean request
half-close. A later reset after a harmless hangup is handled in the code but
does not yet have a dedicated regression method.

## Checks not run and rationale

The canonical Stock and patched host qualifications require the independent
prerequisites above. PR CI and SonarQube Cloud are evaluated at the current
head before merge.

## Final diff and review status

The scoped C patch and subsequent poll-helper refactor received independent
read-only reviews without a blocking finding. The test review improved EOF
timing and transaction correlation.
Current-head PR checks, SonarQube Cloud results, and merge state are assessed
before integration.
