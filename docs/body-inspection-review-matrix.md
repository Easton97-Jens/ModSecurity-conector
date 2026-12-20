# Body-inspection review matrix

**Language:** English | [Deutsch](body-inspection-review-matrix.de.md)

This current route map covers four native host integrations. Source and build
evidence remain separate from complete hosted HTTP acceptance; no row claims a
complete protocol or runtime matrix.

| Profile | Request / response route | Current boundary |
| --- | --- | --- |
| Apache native | Memory/file request chunks reach P2; APR response brigades reach P4 and preserve native Reject through EOS. | Component/APR controls exist; a complete current httpd protocol/commit matrix is not established. |
| NGINX native | Validated memory/file input is incremental; response chunks and once-only EOS reach P4. | Source/contracts exist; a complete current hosted memory/file and late-abort matrix is not established. |
| HAProxy native HTX | Borrowed HTX request/response blocks and EOS use the native streaming path. | Separate integrated qualification is required for the full protocol/Strict matrix. |
| lighttpd patched native | Validated memory/file chunks reach P2 and response chunks/EOS reach P4. | Source/contracts exist; a complete current patched-host matrix is not established. |

## Shared contract

- Native engine directives own inspection limits and actions. The connectors do
  not infer limits from rules, inject directives, or choose inspection prefixes.
- Offered, retained, and proven inspected bytes are different facts.
  DetectionOnly does not manufacture a disruptive result.
- Common completes P2/P4 once, preserves the first technical error, and rejects
  re-entry after terminal failure. EOS is recorded only when supplied by the host.
- Pointer, range, descriptor, frame, timeout and correlation bounds are safety
  controls, not cumulative body budgets.

## Remaining limits

| Limit | Meaning |
| --- | --- |
| `SecRequestBody*` / `SecResponseBody*` | Native engine policy. |
| HAProxy SPOP frame/message size | One bounded complete sample; inconsistent or unsupported framing fails before the engine. |

Builds, static contracts and component tests prove only their own layers. Current run status is in [readiness](../reports/current/readiness.md);
historical PR closeouts apply only to their recorded revisions.
