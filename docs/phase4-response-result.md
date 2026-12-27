# What the client sees when a Phase-4 rule matches

**Language:** English | [Deutsch](phase4-response-result.de.md)

Phase 4 inspects the response body. A rule such as `phase:4,deny,status:403`
can change the status only while no part of the response has been forwarded.
Apache, NGINX, HAProxy, and lighttpd therefore follow the same rule: **a
response of up to 64 KiB (65536 bytes) waits until Phase 4 is decided.**

## Result by response size

| Response | `safe` | `strict` | `off` (default) |
| --- | --- | --- | --- |
| Up to 64 KiB | Status or redirect of the rule | Status or redirect of the rule | Status or redirect of the rule |
| Larger, a part was already forwarded | Complete response with its original status; the match is logged | The response is cut off | The response is cut off |

- The size counts body bytes, whether the backend sends a `Content-Length`,
  chunks, or closes the connection at the end.
- "Cut off" means: HTTP/1 closes the connection, HTTP/2 and HTTP/3 reset the
  one affected stream. Bytes that were already sent cannot be recalled.
- Without a `Content-Length`, the client may already have every body byte when
  the decision falls, because the end of the response is not known earlier. It
  can still tell that the response is invalid: the final chunk is missing, the
  HTTP/2 or HTTP/3 stream is reset, or HAProxy resets the TCP connection of a
  response that ends with the connection.
- A larger response can still receive the status of the rule when the host has
  the whole response before it forwards the first byte. Examples are a static
  file on Apache and `server.stream-response-body = 0` on lighttpd. Do not
  rely on it.
- `off` does not switch inspection off. It adds no softer handling to the
  decision of the engine.

The wait delays the first byte of a small response until the response is
complete. It does not limit what the engine inspects; that remains the job of
`SecResponseBodyLimit` and `SecResponseBodyLimitAction`, see
[Body-limit ownership](phase4-mode-budget.md).

## Responses that are never held

These responses can stay open for a long time and are forwarded at once. A
late match gets the result of the second table row.

- Media types `text/event-stream`, `application/grpc` and its variants, and
  `multipart/x-mixed-replace`
- Interim responses (`1xx`), protocol upgrades, and `CONNECT`
- NGINX: a backend response with `X-Accel-Buffering: no`
- lighttpd: a backend response that asks for incremental delivery

## Errors while a response is held

| Event | Status for the client |
| --- | --- |
| The backend ends its response too early | `502` |
| The connector or the engine fails | `500` |

After the first byte was forwarded, both cases cut off the response.

## Host settings

| Host | Setting |
| --- | --- |
| Apache | None |
| NGINX | None. `modsecurity_phase4_streaming_only on` switches the wait off |
| HAProxy | Set `tune.bufsize` to at least `81920`. The held response waits in this buffer. With a smaller value HAProxy starts with a warning and releases every response that does not fit |
| lighttpd | None; the hold works with every value of `server.stream-response-body` |

## Protocols

| Client protocol | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| HTTP/1.1 | Yes | Yes | Yes | Yes |
| HTTP/2 | Yes | Yes | Yes | Yes |
| HTTP/3 | Not offered by the host | Yes | Yes, with a QUIC build | Not offered by the host |

Build requirements are in the README of each connector:
[Apache](../connectors/apache/README.md),
[NGINX](../connectors/nginx/README.md),
[HAProxy](../connectors/haproxy/README.md),
[lighttpd](../connectors/lighttpd/README.md).
