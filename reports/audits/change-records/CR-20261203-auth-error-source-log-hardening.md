# Change Record: CR-20261203-auth-error-source-log-hardening

**Language:** English | [Deutsch](CR-20261203-auth-error-source-log-hardening.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-auth-error-source-log-hardening |
| Date (UTC) | 2026-12-03 |
| Base revision | `70bec7f0ec53da41ae81e6096a376e7fe4208359` |

## Motivation and problem statement

The Common authorization error log printed a callback-provided error source
through `%s`. A source containing CR/LF could create an additional log line.
The Native SonarQube Cloud matrix on the base revision reports S5145 findings
for this shared path in Traefik and Envoy targets. This change hardens the log
sink; its pull request still needs an independent Cloud analysis.

## Acceptance criteria

- The authorization runtime error log emits a fixed source label.
- The labels `runtime`, `http_authorization_service`,
  `response_companion_transport` and `traefik_provenance` retain their meaning;
  every other source becomes `unknown`.
- A failing trusted completion callback with a CR/LF source produces exactly
  one expected stderr line and retains the error code and HTTP error status.
- Both Common unit tests pass in plain and ASan/UBSan builds against the pinned
  libModSecurity, with output outside the checkout.

## Implementation decision and rationale

`authorization_error_source_label()` maps the source to compile-time literals
before the logging call. The regression test invokes the trusted completion
callback, captures stderr in the external test work directory and checks the
complete line. It also checks the known labels and the null-error fallback.

## Changed files

- `common/runtime/http_authorization_service.c`
- `common/tests/http_authorization_request_test.c`
- `reports/audits/change-records/CR-20261203-auth-error-source-log-hardening.md`
- `reports/audits/change-records/CR-20261203-auth-error-source-log-hardening.de.md`

## Commands executed

| Command | Result |
| --- | --- |
| `MODE=plain sh common/tests/run-unit-tests.sh` with the pinned libModSecurity prefix and external output root | PASS: Capacity 64/128 and 31 authorization cases, 0 failures |
| `MODE=asan sh common/tests/run-unit-tests.sh` with the same prefix and external output root | PASS: both tests; no ASan/UBSan findings |
| `git diff --check` on the product and test changes | PASS |

## Security impact

The error-source field can no longer introduce callback-controlled line breaks
into this log sink. The callback error classification and the configured HTTP
error-status policy remain effective, as checked by the regression test.

## Runtime evidence

The local test executes the Common callback and error-response path with the
real pinned libModSecurity. It provides no Traefik, Envoy, CRS or client-wire
runtime evidence.

## Known limitations

The source-label allowlist covers this authorization error log. Other log
sinks and unrelated inherited SonarQube Cloud findings require their own
review.

## Remaining risks

A new legitimate source label will appear as `unknown` until it is explicitly
added to the allowlist. Runtime errors still retain their error-code label.

## Checks not run and rationale

Hosted pull-request CI and the current-head SonarQube Cloud Quality Gates are
pending delivery of this branch. Their results must be read back before
integration. The main agent performs manual Secrets scans through the restored
SSH bridge; local automatic Sonar hooks remain suspended by operator direction.

## Final diff and review status

The product and test diff was reviewed locally. This record does not claim a
Cloud Quality Gate pass, completed pull-request review or master integration.
