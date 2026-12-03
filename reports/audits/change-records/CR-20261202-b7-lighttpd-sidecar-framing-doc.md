# Change Record: CR-20261202-b7-lighttpd-sidecar-framing-doc

**Language:** English | [Deutsch](CR-20261202-b7-lighttpd-sidecar-framing-doc.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261202-b7-lighttpd-sidecar-framing-doc |
| Date (UTC) | 2026-12-02 |
| Base revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation and problem statement

Review item B7 asked to support chunked backend responses in the lighttpd
Stock sidecar or to state the limit clearly in the examples. Since #472 the
sidecar uses the Common `Content-Length` parser (B6) and forwards
close-delimited responses. Chunked transfer encoding still fails closed. The
connector guide described this, but the example guide that operators follow
did not.

## Acceptance criteria

- `examples/lighttpd/README.md` and `.de.md` have a "Stock sidecar framing"
  section that covers:
  - identity framing only;
  - `400` for a client request with `Transfer-Encoding` or an upgrade;
  - `502` for a backend response with `Transfer-Encoding: chunked`, an
    upgrade or `101`;
  - the advice to configure identity bodies on the private backend.
- The statements match `sidecar_exchange_request()` and
  `sidecar_read_final_response_headers()` in
  `connectors/lighttpd/stock_sidecar/stock_sidecar.c`.

## Implementation decision and rationale

Documentation instead of chunked support. A chunked decoder in the sidecar
would add a new parser on the untrusted backend path and would need its own
fuzzing and host evidence. The fail-closed behavior is safe, and the
documentation makes it visible where operators configure the backend.

## Changed files

- `examples/lighttpd/README.md`
- `examples/lighttpd/README.de.md`
- `reports/audits/change-records/CR-20261202-b7-lighttpd-sidecar-framing-doc.md`
- `reports/audits/change-records/CR-20261202-b7-lighttpd-sidecar-framing-doc.de.md`

## Commands executed

| Command | Result |
| --- | --- |
| Source review of `stock_sidecar.c` (`failure_status = 502`, request path `sidecar_write_error(..., 400, ...)`) | statements confirmed |
| `rtk make check-bilingual-docs`, `rtk make check-doc-links` | passed |
| `ci/tools/new-change-record.py check`, `git diff --check` | passed |

## Security impact

None on behavior. Documents an existing fail-closed boundary.

## Runtime evidence

None collected; the statements are source-verified.

## Known limitations

Chunked backend responses remain unsupported by the Stock sidecar.

## Remaining risks

A backend that always uses chunked encoding cannot be used behind the Stock
sidecar without reconfiguration.

## Checks not run and rationale

No host run; the change is documentation only.

## Final diff and review status

The scoped Parent diff was reviewed before the commit. Pull request CI, review
and the SonarQube Cloud Quality Gate are read back on the pull request.
