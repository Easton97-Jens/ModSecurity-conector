# Body-limit ownership and Phase-4 mode

**Language:** English | [Deutsch](phase4-mode-budget.de.md)

## Ownership

Request inspection limit and action belong to `SecRequestBodyLimit` and
`SecRequestBodyLimitAction`; the independent native `SecRequestBodyNoFilesLimit`
also applies to non-file request data. Response inspection limit and action
belong to `SecResponseBodyLimit` and `SecResponseBodyLimitAction`.
The connector must not supply a body-limit default, infer one from rule text,
inject directives, choose Reject/ProcessPartial, or truncate a body before the
engine. Omitted directives retain native libModSecurity semantics.

| Concern | Owner | Behavior |
| --- | --- | --- |
| P2/P4 inspection and limit actions | libModSecurity | Native directives, results and interventions govern inspection. DetectionOnly retains actual engine semantics. |
| Access and response MIME scope | libModSecurity | `SecRequestBodyAccess`, `SecResponseBodyAccess` and response MIME directives remain native configuration. |
| Input and phase completion | Connector | Offer complete valid chunks, capture native results at every append, retain a disruptive result through EOS, and complete each phase once. |
| Late P4 handling | Connector/host | `off`, `safe`, `strict` select supported host intervention handling, never a body size or limit action. |
| Safety | Connector/host | Retain checked arithmetic, valid pointers, bounded individual frames/messages, descriptors, file ranges, metadata, timeouts and bounded working memory. |

## Removed configuration

The removed Common Runtime, native directive, and HAProxy filter body-size
options remain invalid. Operators configure inspection limits and actions in
libModSecurity; no replacement cumulative connector limit is required.

## Working memory and transport

An incremental work buffer is reused until EOS; its capacity does not determine
the allowed total body size. NGINX file input retains descriptor, regular-file,
range and checked-read validation. Individual body chunks, metadata, and working buffers remain bounded.
These resource controls do not select an engine inspection prefix or action.

For requests, `bytes_inspected=0` means unknown/unproven; retained bytes do not
prove inspection. For responses it counts bytes offered to the engine, not the
native ProcessPartial prefix. Response observations use `uint64_t` and saturate
at `UINT64_MAX`; they add no `SIZE_MAX` or approximately 4-GiB delivery ceiling
on 32-bit hosts, including uninspected responses. Native chunk lengths remain
`size_t`; request arithmetic, pointer/file checks and resource controls remain
checked. An append return value of 0 is operation-specific and must not be
misreported as allocation or file failure when native ProcessPartial permits it.
Native Request Reject may report HTTP 403 during append, whereas another native
path may report 413; the connector preserves the actual result through EOS.

## Native host limits

Independent host request-size controls, such as lighttpd
server.max-request-size, remain host configuration. They are separate from
libModSecurity inspection limits and require profile-specific validation.

## Verification

Inspection fixtures explicitly select native limits/actions, including the
request no-files limit; helpers supply no implicit defaults. Apache preserves
native response Reject at append. Under the supported API contract, its
classification requires an accepted P4 append before EOS, `disruptive=1`,
status 403, a raw NULL redirect URL and no rule ID; log prose is not a signal.
`ProcessPartial`, a rule intervention at EOS and an engine error remain distinct.
After prior FLUSH/body commitment Apache seals the output and aborts in every
mode, including Safe; it retains the native status and first cause without
claiming a second HTTP response. Only a healthy, completed, committed P4 rule
intervention qualifies for the optional-event exception in the
[shared transaction contract](../common/docs/transaction-phase-contract.md#optional-late-safe-rule-events).

Builds and component contracts do not establish complete hosted HTTP/1–HTTP/3,
buffer-ownership or late-abort acceptance. See the
[native-profile matrix](body-inspection-review-matrix.md) for route boundaries and
the [current PR #382 closeout](https://github.com/Easton97-Jens/ModSecurity-conector/blob/48c4672dc07458411288570515bb8357f1e9e581/docs/pr-382-merge-readiness.md) for current results.
