# Change Record: CR-20261211-envoy-nonempty-body-chunks

**Language:** English | [Deutsch](CR-20261211-envoy-nonempty-body-chunks.de.md)


## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-envoy-nonempty-body-chunks |
| Date (UTC) | 2026-12-11 |
| Base revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation and problem statement

The completion log counts all request-body callbacks, including empty end-of-stream callbacks. The Envoy P2 marker fixture needs a separate count of nonempty native inputs.

## Acceptance criteria

Count each successfully processed nonempty request-body chunk once and serialize zero explicitly. Keep the existing chunk and byte counters.

## Implementation decision and rationale

Increment the new counter alongside the existing request-body callback counter after the body progress check.

## Changed files

The Envoy stream summary, JSONL completion record, paired ext_proc README and this Change Record.

## Commands executed

The focused Go test verified two nonempty callbacks plus an empty callback, preservation of the byte and total counters, and explicit zero serialization. The SDK-bound ext_proc build passed.

## Security impact

Completion metadata gains a numeric count and carries no request-body contents.

## Runtime evidence

A native Envoy 1.40.2 TLS run observed a 26-byte request, two nonempty callbacks, rule 1100101, client HTTP 403 and cleanup. The validation used the existing SDK from the same pinned ModSecurity source revision.

## Known limitations

The count describes processed callbacks, including callbacks followed by a transport failure.

## Remaining risks

Consumers must correlate the count with the same transaction, body length and client outcome.

## Checks not run and rationale

Hosted checks and promotion depend on separate Framework and Parent delivery.

## Final diff and review status

Prepared in an isolated Parent branch for joint verification with the Framework fixture.
