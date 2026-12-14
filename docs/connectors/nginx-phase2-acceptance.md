# NGINX: Phase 2 runtime acceptance plan

**Language:** English | [Deutsch](nginx-phase2-acceptance.de.md)

Status: plan only, `NOT EXECUTED`. Scope: this repository's `nginx` profile
(`native-nginx-http-module`), HTTP/1.1, direct local upstream. A build of
the separate upstream OWASP connector is not evidence for this route.

## Set up an isolated run

Use an unprivileged user and an isolated runner or disposable environment.
Bind both NGINX and an instrumented echo backend to loopback; use distinct
ports and run-local config, PID, log, and temporary paths. Do not reuse a
production listener or ruleset. Record the Parent and Framework commits,
NGINX build/version, module and libModSecurity revisions, effective route,
protocol, WAF blocking/body-access and proxy request-buffering settings.
Use a fresh run ID. See the [NGINX guide](nginx.md) for
`make check-config-nginx` and `make full-lifecycle-nginx`; a separate
focused probe is needed if the selected suite does not record backend receipt.

## Check both outcomes

Use only synthetic POST bodies. Enable body inspection and blocking and load
a test-only Phase 2 rule that denies an inert marker in the body with HTTP 403.
Give each request a different correlation ID; the backend must record on
receipt, before generating a response. Capture the client result, the WAF
decision and the backend receipt log for the same run.

| Case | Expected client result | Expected WAF evidence | Expected backend receipt |
| --- | --- | --- | --- |
| Ordinary POST, no marker | Backend's 2xx | No deny for that ID | Exactly one receipt with that ID |
| POST with synthetic marker | 403 | Test-rule Phase 2 deny for that ID | No receipt with that ID |
| Ordinary POST after denial | Backend's 2xx | No deny for that ID | Exactly one receipt with that ID |

Confirm both control receipts and flush the recorder before interpreting a
missing entry. A client-side 403 alone does not pass. Capture expected versus
observed values, rule ID, and artifact paths. If setup or logging cannot
support the assertion, record `BLOCKED`; unrun cases remain
`NOT EXECUTED`; a contrary observation is `FAIL`. Stop both test processes
and keep only sanitized evidence under the run ID.

A pass covers only this case, configuration and source revision. It does not
promote the selected core in the [readiness report](../../reports/current/readiness.md),
nor establish CRS coverage, other protocols, other routes, or production readiness.
