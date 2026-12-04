# Change Record: CR-20261203-nginx-p2-limit-evidence

**Language:** English | [Deutsch](CR-20261203-nginx-p2-limit-evidence.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-nginx-p2-limit-evidence |
| Date (UTC) | 2026-12-03 |
| Base revision | `64e198501445ca79316d21b627a3018a46070286` |

## Motivation and problem statement

Native NGINX request-body events lacked the Engine retained byte count and the observed ProcessPartial result. Aggregate H1 request-header rejection used an internal error response.

## Acceptance criteria

Record one native P2 completion with offered and retained counts. An actual Engine Reject keeps its existing client status and one rejection event. The lifecycle retains exactly one transaction cleanup. H1 requests at the header count and byte limits are admitted. A request over either aggregate limit returns HTTP 431.

## Implementation decision and rationale

Query the Engine retained length after P2 processing. Record the observed append return and count. Emit a bounded completion event through the existing optional sink. Keep the existing terminal error event as the rejection entry. Distinguish invalid headers from aggregate H1 overflow before mapping the header list.

Follow-up for SonarQube Cloud: the three P2 evidence members share the nested `request_body_evidence` structure, so the context stays within the field limit. The completion event takes a `const` context and selects the limit outcome with an `if`/`else` chain.

## Changed files

`connectors/nginx/src/ngx_http_modsecurity_access.c` and `connectors/nginx/src/ngx_http_modsecurity_common.h`.

## Commands executed

The native `check-nginx-c17` compiler check and development module link passed. Three isolated H1 requests and their valid controls passed on the development module source at `f5fde830`. The four native H1 header limits and a control passed on the development module source at `32200f22`.

After the Sonar follow-up, `make check-nginx-c17` passed again. With Framework PR #234, `check-nginx-common-adoption.py` (77 PASS), `test_nginx_common_adoption` (125 tests OK) and `test_nginx_request_native_results` (including three evidence cases) passed against this head.

## Security impact

Observations contain bounded counts and the existing redacted request metadata. Request-body processing and enforcement keep their existing Engine ownership.

## Runtime evidence

With a 16-byte Engine limit, 16 bytes returned HTTP 200 and retained 16 bytes. A 17-byte Reject returned HTTP 403, emitted one rejection event and did not reach the origin. A 17-byte ProcessPartial returned HTTP 200 and retained a 16-byte prefix. Each case had a successful control and verified cleanup. Requests at 256 fields and 65,536 name/value bytes returned HTTP 200. Requests at 257 fields and 65,537 name/value bytes returned HTTP 431. Each header case emitted one cleanup.

## Known limitations

Native NGINX P2 starts after the host collects the request body. Framework catalog admission and canonical runtime evidence require the bound H1 runners and an exact pinned build.

## Remaining risks

Additional Engine configuration and file-backed request body variants remain outside the observed development run.

## Checks not run and rationale

The full lifecycle matrix requires the canonical P2 runner integration. This change validates the native observations with targeted inputs.

## Final diff and review status

The native change was reviewed against the original accept, reject, and cleanup paths. GitHub evaluates the published pull-request head. This PR depends on Framework #234 and waits for the separate submodule-update PR; it carries no gitlink change.
