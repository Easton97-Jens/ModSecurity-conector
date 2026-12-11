# Change Record: CR-20261204-b7-lighttpd-chunked

**Language:** English | [Deutsch](CR-20261204-b7-lighttpd-chunked.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261204-b7-lighttpd-chunked |
| Date (UTC) | 2026-12-04 |
| Base revision | `5433964cb13f3f7c0f637c6f8e283902050e9216` |

## Motivation and problem statement

Review item B7: the Stock lighttpd sidecar rejected `Transfer-Encoding:
chunked` in both directions. Clients that stream a request body received `400`,
and a backend that streams its response produced `502`. Deployments had to
force identity bodies on both sides. The operator chose to implement chunked
transfer coding with size limits.

## Acceptance criteria

- Exactly one `Transfer-Encoding` field with the single coding `chunked` is
  accepted per direction. A `Content-Length` next to it, other or additional
  codings, a second field, and the coding on a `1xx` or `204` response fail
  closed: requests with `400` before the upstream, responses with `502` before
  commitment.
- The decoder bounds each chunk-size line to 1024 bytes (CR included), rejects
  sizes that do not fit `size_t`, requires CRLF without whitespace, bare LF,
  control or non-ASCII bytes, discards extensions, and rejects any trailer
  field.
- A chunked request body is decoded into the private spool. Each block passes
  disk admission before the engine sees it, the aggregate spool budget bounds
  it (`503`), and the upstream receives the decoded body with
  `Content-Length` only after native P2 allows it.
- A chunked upstream response is decoded block by block for P4 and framed
  again as chunks for the client. The last chunk is written only after P4
  finished without a Strict abort; a Strict abort, a framing error, or an
  upstream EOF before the last chunk leaves the client message incomplete.
- Exchanges without the coding behave as before.

## Implementation decision and rationale

- The decoder (`sidecar_chunked_decode` and its byte helpers) works in place on
  the existing 2 KiB I/O buffer. It needs no extra memory per exchange, and the
  data bytes keep the order in which they arrived.
- `sidecar_reserve_request_spool` replaces the one-shot preallocation. The
  `Content-Length` path calls it once, as before; the chunked path grows the
  same reservation block by block, so both share one budget and one failure
  status.
- Re-chunking towards the client, instead of a close-delimited body, keeps a
  Strict P4 abort and an upstream failure visible to the client: a message
  without its last chunk is incomplete by definition.
- Trailer fields are rejected rather than discarded: they could carry fields
  that neither P1 nor P3 inspected.
- The `Transfer-Encoding` field stays in the header list that Common passes to
  libModSecurity, as on native hosts. The sidecar removes it only on the
  forwarded messages.
- The new helpers carry the prefix `sidecar_chunked_`. The Framework recipe
  for the extracted sidecar callers (i10 fixture, SonarQube Cloud native
  capture) extracts them by that prefix. That Framework change was merged
  first and reached this repository through the dedicated submodule update.
  This pull request changes no gitlink.

## Changed files

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md`, `README.de.md`
- `examples/lighttpd/README.md`, `README.de.md`
- `reports/audits/change-records/CR-20261204-b7-lighttpd-chunked.md` (EN/DE)

## Commands executed

- `make -C connectors/lighttpd build-lighttpd-stock-sidecar` with the pinned
  libModSecurity (`-Wall -Wextra -Werror`): PASS.
- `make -C connectors/lighttpd self-test-lighttpd-stock-sidecar` (active
  inventory): 1 test OK.
- With the Framework change and `ON_DEMAND_TESTS=1`:
  - `test_stock_sidecar_contract.py`: 75 tests. Only
    `test_supplied_argv_profiles_start_as_unprivileged_service_uid` fails
    (4 subtests, `unsafe sticky directory child` from the local temporary
    path). It fails the same way on `master`.
  - All ten chunked and unsafe-framing tests pass, including the decoder and
    spool-growth white-box tests.
  - `test_lighttpd_i10_adapter_errors`: 14 tests OK.
- With the previous Framework recipe, the i10 fixture build fails on the new
  helpers. This shows why the Framework change had to come first.

## Security impact

The change widens the accepted HTTP/1.1 framing of a traffic owner, so the
decoder fails closed on every request smuggling signal it can detect: a coding
next to a length, duplicate or unknown codings, whitespace or bare LF in
framing, oversized size lines, size overflow, and trailers. Request bodies
still reach the upstream only after native P2. The upstream never sees the
coding. Response bytes pass P4 before the client receives them, and the client
message completes only after P4. Spool admission, the aggregate disk budget,
and the absolute exchange deadline also bound chunked bodies.

## Runtime evidence

Loopback component evidence of the real C sidecar against a fake private
upstream (see Commands executed). No run with a Stock lighttpd backend.

## Known limitations

- Chunk extensions are discarded and trailer fields are rejected, not
  forwarded.
- Only the single coding `chunked` is supported; compressed transfer codings
  fail closed.

## Remaining risks

The real-backend run with an unchanged Stock lighttpd host has not covered
chunked framing yet; the component tests cover the sidecar alone.

## Checks not run and rationale

- Real-backend run with a Stock lighttpd host: needs the operator-attested
  artifact path; not part of this change.
- None beyond the above. The local Sonar pre-commit and pre-push hooks run on
  the commit; SonarQube Cloud on the pull request applies.

## Final diff and review status

The scoped diff was reviewed file by file before the commit. Pull request CI,
review and the SonarQube Cloud Quality Gate are read back on the pull request;
this record makes no claim about them.
