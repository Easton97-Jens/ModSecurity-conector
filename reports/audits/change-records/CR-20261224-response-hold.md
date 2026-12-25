# Change Record: CR-20261224-response-hold

**Language:** English | [Deutsch](CR-20261224-response-hold.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261224-response-hold |
| Date (UTC) | 2026-12-24 |
| Base revision | `b346df355180e29fce87d6d5527ead001c118b70` |

## Motivation and problem statement

The connectors answered a Phase 4 match differently. Depending on the host and on how the application sent the response, the client received the status of the rule, the complete original response, or a response that looked complete although `strict` had closed the connection. The number of parallel connections also differed: the lighttpd Stock sidecar served 16, and the Traefik middleware held 8 requests.

## Acceptance criteria

- With `safe` and `strict`, Apache, NGINX, and both lighttpd routes answer a Phase 4 match in a response of up to 64 KiB with the status of the rule.
- In `strict`, a client can recognize that a longer response with declared length or chunk framing was aborted.
- `off`, event streams, and gRPC keep their behavior.
- The hold never limits what the engine inspects.
- At least 120 parallel connections succeed on these four routes.

## Implementation decision and rationale

| Area | Change |
| --- | --- |
| Common | `phase4_hold.h` defines the shared limit of 64 KiB and the exceptions. The Runtime reports when the engine rejected a response at `SecResponseBodyLimit`, so a host can end it at once. |
| Apache, NGINX, lighttpd patched, Stock sidecar | They keep the headers and up to 64 KiB of the body back until Phase 4 has decided. In `strict` they also keep the last data of a longer response back. |
| Aborted upstream | An upstream that breaks off a held response now yields an error status instead of a truncated `200`. |
| Stock sidecar | 128 parallel connections instead of 16. The new option `--max-connections` accepts 1 to 1024, and the launcher accepts it in the profile records. |
| Traefik middleware | 128 held requests instead of 8. The new option `maxHeldRequests` accepts 1 to 4096. |
| Traefik engine service | 128 parallel workers instead of 64. `--max-workers` accepts up to 1024 instead of 256. |
| Authorization service of ext_authz and forwardAuth | 128 parallel connections instead of 8. `--max-connections` accepts up to 1024 instead of 64. |
| Envoy ext_proc | Request header values may be longer than 4096 bytes; the configured header limits apply. The request line may have 8192 bytes. |
| Status | Request headers above the limit yield `431` instead of `413`. |
| `.gitleaksignore` | Entries that no scanned branch needs were removed. |
| Documentation | `docs/phase4-mode-budget.md` describes the hold once for all connectors. The other documents link to it. |

A smaller limit would leave many ordinary pages unprotected. A larger one costs memory for every connection and delays more responses. HAProxy, Envoy, and Traefik follow in separate changes.

## Changed files

- `common/include/msconnector/phase4_hold.h`, `common/runtime/`, `common/src/error.c`
- `connectors/apache/src/`, `connectors/nginx/src/`, `connectors/lighttpd/`
- `connectors/envoy/ext_proc/`, `connectors/traefik/native_middleware/`, `connectors/traefik/src/`
- `.gitleaksignore`, `.codex/context/phase4-target-semantics.md`
- `connectors/apache/capabilities.json`, `connectors/nginx/capabilities.json`, `connectors/lighttpd/capabilities.json`
- `README.md` and `README.de.md` (connector status), `docs/`, `common/docs/`, the README files of the changed connectors and their examples
- Generated: Apache configuration reference and `reports/connector-configuration-inventory.json`
- This Change Record pair

## Commands executed

All services listened on 127.0.0.1 only. The hosts were Apache httpd 2.4.72, NGINX 1.31.11, and lighttpd, with libModSecurity 3.0.19.

| Command | Result |
| --- | --- |
| Comparison of the four routes with 52 probes each, `safe` and `strict` | Phases 1 to 4 give the same result on all routes; 120 of 120 parallel requests succeed |
| Responses of 64 KiB and 64 KiB plus one byte, with declared length and with chunk framing | exact limit on all routes |
| NGINX with HTTP/1.1, HTTP/2, and server-side includes | expected results |
| 120 parallel requests through Traefik native and Envoy ext_authz | 120 of 120 succeed; before, 8 and 90 to 120 |
| Builds with `-Wall -Wextra -Werror` | exit 0 |
| Active test groups of the Framework, 17 groups | same result as on the base revision: 14 pass, 3 fail for reasons of the local environment |
| Framework modules for Apache, NGINX, lighttpd, and the option reference | exit 0 |
| Generator, bilingual, link, variable, path, example matrix, and SPDX checks | exit 0 |
| `gitleaks` for the commits | no leaks found |

## Security impact

A Phase 4 rule now protects more responses, because the client receives nothing before the decision. No rule check, limit, or redaction becomes weaker. The hold needs up to 64 KiB of memory for each waiting response. The higher connection limits also raise the maximum memory use.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

- A slow response of up to 64 KiB reaches the client only at its end.
- Behind the Stock sidecar, a response that ends with the connection gives the client no way to recognize a `strict` abort.
- Hosts still differ outside Phase 4. Apache accepts at most 100 request headers by default, and NGINX accepts request bodies of 1 MiB by default.
- An upstream that breaks off yields `500` in patched lighttpd and `502` on the other routes.
- The option references do not list `--max-connections` and `maxHeldRequests` yet. Their generator belongs to the Framework.

## Remaining risks

An application that needs its partial output early must use `off` or an event stream type. This changes the behavior of existing `safe` and `strict` installations.

## Checks not run and rationale

- Host and runtime campaigns: they need a separate authorization.
- Local Sonar secrets scan: `gitleaks` checked the commits instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
