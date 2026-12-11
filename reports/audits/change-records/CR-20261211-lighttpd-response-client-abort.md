# Change Record: CR-20261211-lighttpd-response-client-abort

**Language:** English | [Deutsch](CR-20261211-lighttpd-response-client-abort.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-lighttpd-response-client-abort |
| Date (UTC) | 2026-12-11 |
| Base revision | `97020285` (the tested Lighttpd source was unchanged from `d77b6d3a`) |

## Motivation and acceptance criteria

During an idle upstream response, a Stock sidecar worker did not observe a
client reset until its exchange deadline. The upstream socket stayed open
despite the client having gone away. A fix must close that upstream promptly,
record the cancellation for the same transaction without a fabricated P4 EOS,
and preserve a complete response for a client that only half-closes its request
direction. A subsequent exchange must remain healthy.

## Implementation decision

While waiting for upstream connect, read, or write readiness during response
handling, poll the client socket for errors as well. A clean client half-close
is not a cancellation; after a harmless hangup, short upstream waits recheck
the client for a later reset. Latch a confirmed reset so that a later deadline
does not replace its client-cancel classification. The normal exchange cleanup
closes the upstream without finishing the response body or sending a final
chunk after cancellation.

## Changed files

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md` and `README.de.md`
- This English/German Change Record pair.

## Validation and evidence

- The Stock sidecar compiled with C17, `-Wall -Wextra -Werror`, and the pinned
  ModSecurity SDK.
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

## Security impact and limits

The fix releases the upstream and worker after an observed client reset rather
than retaining them until the exchange timeout. It does not relax request
framing, response limits, rule decisions, or the one-exchange connection model.
The tests above are sidecar component evidence. A qualified Stock lighttpd host
run still requires independent operator attestation of the exact host and
sidecar artifacts; patched host qualification has a separate protected-runtime
prerequisite. Neither host result is claimed by this record.

## Final review status

The scoped C patch received an independent read-only review without a blocking
finding. The test review improved EOF timing and transaction correlation.
Current-head PR checks, SonarQube Cloud results, and merge state are assessed
before integration.
